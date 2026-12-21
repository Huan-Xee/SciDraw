//! Project I/O. Archive members are never extracted to the filesystem.
//! All persistent writes are staged and flushed in the destination directory.
mod journal;
#[cfg(target_os = "macos")]
mod output;
#[cfg(windows)]
mod windows;
pub use journal::{clear_recovery, quarantine_delta, read_recovery, Recovery};
#[cfg(target_os = "macos")]
pub use output::OutputDirectory;
use scidraw_archive::photo;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
};
#[cfg(unix)]
use std::{
    ffi::CString,
    io::Error,
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
};
use uuid::Uuid;
#[cfg(windows)]
pub use windows::OutputDirectory;
#[cfg(windows)]
use windows::{open, publish_new, same_file};
type Res<T> = Result<T, String>;
const MAX: u64 = 32 << 20;
const CONFLICT: &str = "磁盘上的原件已变更或无法核对。请另存副本，或重新打开原件。";
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub fn directory(path: &Path) -> Res<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o700);
    builder.recursive(true).create(path).map_err(err)?;
    let metadata = fs::symlink_metadata(path).map_err(err)?;
    #[cfg(windows)]
    windows::reject_reparse(&metadata).map_err(err)?;
    if !metadata.is_dir() {
        return Err("数据目录无效。".into());
    }
    Ok(())
}
pub fn lease(dir: &Path) -> Res<File> {
    directory(dir)?;
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    options
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    #[cfg(windows)]
    windows::no_follow(&mut options);
    let f = options
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join(".workspace.lock"))
        .map_err(err)?;
    #[cfg(windows)]
    windows::reject_reparse(&f.metadata().map_err(err)?).map_err(err)?;
    f.try_lock()
        .map_err(|_| "另一个 SciDraw 窗口正在使用此恢复目录。".to_string())?;
    Ok(f)
}
pub fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
#[cfg(unix)]
fn open(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
}
#[cfg(unix)]
fn same_file(_: &File, before: &fs::Metadata, path: &Path) -> Res<bool> {
    let after = fs::symlink_metadata(path).map_err(|_| CONFLICT)?;
    Ok(before.len() == after.len()
        && before.dev() == after.dev()
        && before.ino() == after.ino()
        && before.mtime() == after.mtime()
        && before.mtime_nsec() == after.mtime_nsec())
}
#[cfg(target_os = "macos")]
fn publish_new(stage: &Path, path: &Path) -> std::io::Result<()> {
    let a = CString::new(stage.as_os_str().as_bytes())?;
    let b = CString::new(path.as_os_str().as_bytes())?;
    // SAFETY: both paths are NUL terminated and live for the exclusive rename.
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_EXCL) } != 0 {
        return Err(Error::last_os_error());
    }
    Ok(())
}
fn read_file(f: File) -> Res<Vec<u8>> {
    let m = f.metadata().map_err(err)?;
    if !m.is_file() || m.len() > MAX {
        return Err("请选择不超过 32 MiB 的普通文件。".into());
    }
    let mut bytes = Vec::with_capacity(m.len() as usize);
    f.take(MAX + 1).read_to_end(&mut bytes).map_err(err)?;
    if bytes.len() as u64 != m.len() {
        return Err("读取文件时内容发生变化，请重试。".into());
    }
    Ok(bytes)
}
pub fn read(path: &Path) -> Res<Vec<u8>> {
    read_file(open(path).map_err(err)?)
}
pub fn existing(path: &Path) -> Res<Option<String>> {
    match open(path) {
        Ok(f) => Ok(Some(digest(&read_file(f)?))),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(err(e)),
    }
}
struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
enum Commit<'a> {
    New,
    Replace(&'a str),
    Journal,
}
fn write(path: &Path, data: &[u8], mode: Commit) -> Res<()> {
    let dir = path.parent().ok_or("请选择本机文件位置。")?;
    let stage = Stage(dir.join(format!(".scidraw-{}.tmp", Uuid::new_v4())));
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    options.mode(0o600);
    let mut out = options
        .create_new(true)
        .write(true)
        .open(&stage.0)
        .map_err(err)?;
    out.write_all(data).map_err(err)?;
    out.sync_all().map_err(err)?;
    drop(out);
    match mode {
        Commit::New => {
            if let Err(e) = publish_new(&stage.0, path) {
                return Err(if e.kind() == ErrorKind::AlreadyExists {
                    "目标文件已经存在，请换一个文件名。".into()
                } else {
                    err(e)
                });
            }
        }
        Commit::Replace(expect) => {
            let mut original = open(path).map_err(|_| CONFLICT)?;
            original.try_lock().map_err(|_| CONFLICT)?;
            let before = original.metadata().map_err(err)?;
            if !before.is_file() {
                return Err(CONFLICT.into());
            }
            let mut hash = Sha256::new();
            let n =
                std::io::copy(&mut (&mut original).take(before.len()), &mut hash).map_err(err)?;
            if n != before.len()
                || !same_file(&original, &before, path)?
                || format!("{:x}", hash.finalize()) != expect
            {
                return Err(CONFLICT.into());
            }
            fs::rename(&stage.0, path).map_err(err)?;
            drop(original);
        }
        Commit::Journal => fs::rename(&stage.0, path).map_err(err)?,
    }
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}
pub fn save(path: &Path, data: &[u8], expected: Option<&str>) -> Res<()> {
    write(path, data, expected.map_or(Commit::New, Commit::Replace))
}
fn field_bound(bytes: &[u8]) -> usize {
    bytes.iter().filter(|b| **b == b':').count()
}

fn validate_budget(doc: &Value, bytes: usize, fields: usize) -> Res<()> {
    let pages = doc
        .get("pages")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let nodes = std::iter::once(doc)
        .chain(pages.iter().filter_map(|p| p.get("content")))
        .filter_map(|page| page["nodes"].as_array())
        .flatten();
    let mut snapshots = 0;
    let mut photos = std::collections::HashSet::new();
    let mut payload = 0;
    for node in nodes {
        snapshots += usize::from(node.get("snapshot").is_some());
        if node["type"] == "core.photo" {
            photos.insert(node["params"]["key"].as_str().ok_or("照片缺少标识。")?);
            payload += node["photoData"].as_str().ok_or("照片缺少数据。")?.len();
        }
    }
    if snapshots > 1000 - 4 {
        return Err("每个工程最多保存 996 份插件快照。请减少插件实例，或拆分到独立工程。".into());
    }
    if snapshots + photos.len() > 1000 - 4 {
        return Err("每个工程的照片与插件快照合计最多 996 份。".into());
    }
    // PNG bytes live in separate members. Do not repack large photographic
    // projects on a move if every member is already safely below the limits.
    let body = bytes.saturating_sub(payload);
    if bytes > 30 << 20 || body > 8 << 20 || (body > 1 << 20 && fields > 200_000) {
        encode(doc)?;
    }
    Ok(())
}

fn checked_body(doc: &Value) -> Res<Vec<u8>> {
    let body = serde_json::to_vec(doc).map_err(err)?;
    if body.len() as u64 > MAX {
        return Err("恢复记录过大。".into());
    }
    validate_budget(doc, body.len(), field_bound(&body))?;
    Ok(body)
}
pub fn checkpoint(path: &Path, doc: &Value) -> Res<()> {
    write(path, &checked_body(doc)?, Commit::Journal)?;
    let _ = fs::remove_file(path.with_extension("delta"));
    Ok(())
}

fn lock_record(mut snapshot: Value, node: &Value) -> Res<Value> {
    let fields = snapshot.as_object_mut().ok_or("无效的图元快照。")?;
    fields.remove("parts");
    fields.remove("ports");
    fields.insert("type".into(), node["type"].clone());
    fields.insert("snapshotRef".into(), node["snapshotRef"].clone());
    Ok(snapshot)
}
// Always walk the active page first, then inactive pages in manifest order.
// Both directions must use the same order to verify the resource lock table.
fn visit_nodes(body: &mut Value, mut visit: impl FnMut(&mut Value) -> Res<()>) -> Res<()> {
    let mut page = |data: &mut Value| {
        let nodes = data
            .get_mut("nodes")
            .and_then(Value::as_array_mut)
            .ok_or("工程节点列表无效。")?;
        nodes.iter_mut().try_for_each(&mut visit)
    };
    page(body)?;
    if let Some(pages) = body.get_mut("pages") {
        for entry in pages.as_array_mut().ok_or("工程画板列表无效。")? {
            if let Some(content) = entry.get_mut("content") {
                page(content)?;
            }
        }
    }
    Ok(())
}

pub fn encode(doc: &Value) -> Res<Vec<u8>> {
    let mut body = doc.clone();
    let mut files = BTreeMap::new();
    let mut locks = vec![];
    visit_nodes(&mut body, |node| {
        if node["type"] == "core.photo" {
            let bytes = photo::bytes(&node["photoData"], &node["params"])?;
            let path = photo_path(node)?;
            files.entry(path).or_insert(bytes);
            node.as_object_mut().unwrap().remove("photoData");
        }
        if let Some(snapshot) = node
            .as_object_mut()
            .ok_or("工程节点无效。")?
            .remove("snapshot")
        {
            let name = node["snapshotRef"].as_str().ok_or("图元快照缺少引用。")?;
            if !name.starts_with("snapshots/")
                || files
                    .insert(name.into(), serde_json::to_vec(&snapshot).map_err(err)?)
                    .is_some()
            {
                return Err("快照引用重复或无效。".into());
            }
            locks.push(lock_record(snapshot, node)?);
        }
        Ok(())
    })?;
    for (name, object) in [
        ("document.json", body),
        (
            "styles.json",
            json!({"paper":{"neutral":"#CEDBE8","emphasis":"#215B9C"}}),
        ),
        (
            "resources.lock.json",
            json!({"plugins":locks,"fonts":["Helvetica Neue","PingFang SC"]}),
        ),
    ] {
        files.insert(name.to_owned(), serde_json::to_vec(&object).map_err(err)?);
    }
    let data = scidraw_archive::pack(&files)?;
    if &decode(&data)? != doc {
        return Err("工程回读与保存前不一致。".into());
    }
    Ok(data)
}
fn photo_path(node: &Value) -> Res<String> {
    let id = node["params"]["key"]
        .as_str()
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("照片标识无效。")?;
    Ok(format!("media/{id}.png"))
}
pub fn decode(data: &[u8]) -> Res<Value> {
    let mut files = scidraw_archive::unpack(data)?;
    let mut take = |name: &str| {
        scidraw_archive::object(
            &files
                .remove(name)
                .ok_or_else(|| format!("工程缺少 {name}"))?,
        )
    };
    let mut body = take("document.json")?;
    let locks = take("resources.lock.json")?;
    if take("styles.json")?.get("paper").is_none() {
        return Err("工程样式损坏。".into());
    }
    let mut records = vec![];
    let mut used = std::collections::BTreeSet::new();
    let mut expanded = 0usize;
    visit_nodes(&mut body, |node| {
        if node.get("photoData").is_some() {
            return Err("工程内含未声明的图片。".into());
        }
        if node["type"] == "core.photo" {
            let path = photo_path(node)?;
            let bytes = files.get(&path).ok_or("工程缺少引用的照片。")?;
            expanded += bytes.len().div_ceil(3) * 4;
            if expanded > MAX as usize {
                return Err("照片展开后的总容量超过 32 MiB，请拆分工程。".into());
            }
            photo::verify(bytes, &node["params"])?;
            node["photoData"] = photo::encode(bytes).into();
            used.insert(path);
        }
        if !node.is_object() || node.get("snapshot").is_some() {
            return Err("工程内含未声明快照。".into());
        }
        if let Some(name) = node.get("snapshotRef") {
            let path = name
                .as_str()
                .filter(|s| s.starts_with("snapshots/"))
                .ok_or("快照引用无效。")?;
            let snapshot = scidraw_archive::object(
                &files
                    .remove(path)
                    .ok_or_else(|| format!("工程缺少快照 {path}"))?,
            )?;
            records.push(lock_record(snapshot.clone(), node)?);
            node["snapshot"] = snapshot;
        }
        Ok(())
    })?;
    for path in used {
        files.remove(&path);
    }
    if !files.is_empty() || locks["plugins"].as_array() != Some(&records) {
        return Err("图元快照与资源清单不匹配。".into());
    }
    Ok(body)
}

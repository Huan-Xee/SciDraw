//! Local project history. A version is a complete, independently readable
//! project. A single atomic rename commits content and metadata together.
//! The webview can select a record, but cannot supply a filesystem path.
use crate::{storage, workspace::Workspace, Res};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const AUTO_LIMIT: usize = 30;
const AUTO_BYTES: u64 = 256 << 20;
struct Entry {
    file: PathBuf,
    key: String,
    stamp: u64,
    revision: u64,
    pages: usize,
    digest: String,
    name: String,
    size: u64,
}
impl Entry {
    fn read(item: fs::DirEntry) -> Option<Self> {
        if !item.file_type().ok()?.is_file() {
            return None;
        }
        let file = item.path();
        let stem = file.file_name()?.to_str()?.strip_suffix(".scidraw")?;
        let mut parts = stem.splitn(5, '-');
        let stamp = parts.next()?.parse::<u64>().ok()?;
        let revision = parts.next()?.parse().ok()?;
        let pages = parts.next()?.parse().ok()?;
        let digest = parts.next()?.to_string();
        let name = parts.next()?.to_owned();
        if digest.len() != 64
            || !digest.bytes().all(|c| c.is_ascii_hexdigit())
            || stamp > 8_640_000_000_000_000
        {
            return None;
        }
        let key = storage::digest(stem.as_bytes());
        let size = item.metadata().ok()?.len();
        Some(Self {
            file,
            key,
            stamp,
            revision,
            pages,
            digest,
            name,
            size,
        })
    }
    fn summary(&self) -> Value {
        json!({"id":self.key,"date":self.stamp,"name":self.name,"auto":self.name.is_empty(),"revision":self.revision,"pages":self.pages,"bytes":self.size})
    }
}

fn entries(folder: &Path) -> Res<Vec<Entry>> {
    let mut items: Vec<_> = fs::read_dir(folder)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter_map(Entry::read)
        .collect();
    items.sort_unstable_by_key(|e| std::cmp::Reverse(e.stamp));
    Ok(items)
}

impl Workspace {
    fn version_dir(&self) -> Res<PathBuf> {
        let id = self.active_document()["documentId"]
            .as_str()
            .ok_or("当前工程没有标识。")?;
        let base = self.root().join("Versions");
        storage::directory(&base)?;
        let dir = base.join(storage::digest(id.as_bytes()));
        storage::directory(&dir)?;
        Ok(dir)
    }

    pub fn versions(&self) -> Res<Value> {
        Ok(Value::Array(
            entries(&self.version_dir()?)?
                .iter()
                .map(Entry::summary)
                .collect(),
        ))
    }

    fn version_doc(&self, key: &str) -> Res<Value> {
        let row = entries(&self.version_dir()?)?
            .into_iter()
            .find(|e| e.key == key)
            .ok_or("版本已不存在，请刷新列表。")?;
        let bytes = storage::read(&row.file)?;
        if storage::digest(&bytes) != row.digest {
            return Err("历史版本已被修改，当前图稿保持不变。".into());
        }
        let doc = storage::decode(&bytes)?;
        if doc["documentId"] != self.active_document()["documentId"]
            || doc["revision"] != row.revision
        {
            return Err("版本标识与当前工程不符。".into());
        }
        Ok(doc)
    }

    pub fn read_version(&self, key: &str) -> Res<Value> {
        let doc = self.version_doc(key)?;
        self.validate_version(doc)
    }

    pub fn retain_saved(
        &self,
        bytes: &[u8],
        revision: u64,
        count: usize,
        name: &str,
    ) -> Res<String> {
        let dir = self.version_dir()?;
        let rows = entries(&dir)?;
        let digest = storage::digest(bytes);
        if name.is_empty() {
            if let Some(previous) = rows.iter().find(|r| r.digest == digest) {
                if storage::existing(&previous.file)?.as_deref() == Some(&digest) {
                    return Ok(previous.key.clone());
                }
            }
        }
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_millis() as u64;
        let stamp = time.max(rows.first().map_or(0, |r| r.stamp + 1));
        let file = dir.join(format!(
            "{stamp}-{revision}-{count}-{digest}-{name}.scidraw"
        ));
        storage::save(&file, bytes, None)?;
        let key = storage::digest(file.file_stem().unwrap().as_encoded_bytes());
        if name.is_empty() {
            // Only rotate app-managed automatic saves. Never prune named or
            // externally modified records, even if the quota is exceeded.
            let mut total = bytes.len() as u64;
            for (i, item) in rows.iter().filter(|e| e.name.is_empty()).enumerate() {
                total = total.saturating_add(item.size);
                if (i + 2 > AUTO_LIMIT || total > AUTO_BYTES)
                    && storage::existing(&item.file).ok().flatten().as_ref() == Some(&item.digest)
                {
                    let _ = fs::remove_file(&item.file);
                }
            }
        }
        Ok(key)
    }

    pub fn mark_version(&mut self, label: &str) -> Res<String> {
        let name = label.trim();
        if name.is_empty()
            || name.chars().count() > 28
            || name.len() > 112
            || name.chars().any(|c| {
                c.is_control()
                    || matches!(c, '/' | ':')
                    || (cfg!(windows) && matches!(c, '\\' | '<' | '>' | '"' | '|' | '?' | '*'))
            })
        {
            return Err("请填写版本名称，最多 28 个字符，不能含斜杠或冒号。".into());
        }
        let doc = self.doc();
        self.retain_saved(
            &storage::encode(&doc)?,
            self.revision(),
            page_count(&doc),
            name,
        )
    }

    pub fn restore_version(&mut self, key: &str, revision: u64, page: &str) -> Res<()> {
        if revision != self.revision() || page != self.active_page_id() {
            return Err("图稿已变化，请重新打开历史版本。".into());
        }
        let doc = self.read_version(key)?;
        let before = self.doc();
        if doc == before {
            return Err("当前内容已是该版本。".into());
        }
        self.retain_saved(
            &storage::encode(&before)?,
            revision,
            page_count(&before),
            "",
        )?;
        self.call(json!({"action":"restoreVersion","doc":doc,"revision":revision,"pageId":page}))?;
        Ok(())
    }

    pub fn save_history(&self, doc: &Value, data: &[u8]) -> Res<()> {
        self.retain_saved(data, self.revision(), page_count(doc), "")
            .map(|_| ())
    }

    // Preserve a pre-upgrade original on the first overwrite, including when
    // the user opened it in an older version without any version history.
    pub fn preserve_original(&self, path: &Path, expected: &str) -> Res<()> {
        let data = storage::read(path)?;
        if storage::digest(&data) != expected {
            return Err("原文件已被修改。".into());
        }
        let old = storage::decode(&data)?;
        if old["documentId"] == self.active_document()["documentId"] && old["format"] == "scidraw" {
            self.retain_saved(
                &data,
                old["revision"].as_u64().unwrap_or_default(),
                page_count(&old),
                "",
            )?;
        }
        Ok(())
    }
}
fn page_count(doc: &Value) -> usize {
    doc["pages"].as_array().map_or(1, Vec::len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;
    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("scidraw-versions-{}", Uuid::new_v4())))
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn rename(w: &mut Workspace, title: &str) -> Res<()> {
        let rev = w.revision();
        w.call(
            json!({"action":"edit","revision":rev,"ops":[{"op":"document.rename","title":title}]}),
        )?;
        Ok(())
    }
    #[test]
    fn full_version_restore_is_atomic_undoable_and_does_not_overwrite_disk() -> Res<()> {
        let scratch = Scratch::new();
        let path = scratch.0.join("paper.scidraw");
        let mut w = Workspace::new(&scratch.0)?;
        let original = w.doc();
        let id = w.mark_version("最终校对-甲")?;
        assert!(!w.dirty);
        assert_eq!(w.read_version(&id)?, original);
        w.call(json!({"action":"page","kind":"duplicate","revision":0,"name":"副图"}))?;
        rename(&mut w, "新标题")?;
        w.save(&path)?;
        let changed = w.doc();
        let disk = storage::read(&path)?;
        drop(w);
        let mut w = Workspace::new(&scratch.0)?;
        w.open(&path)?;
        let page = w.active_page_id().to_owned();
        assert!(w.restore_version(&id, 0, &page).is_err());
        assert!(w.restore_version(&id, 2, "stale").is_err());
        assert_eq!(w.doc(), changed);
        w.restore_version(&id, 2, &page)?;
        assert_eq!(w.revision(), 3);
        assert!(w.dirty);
        let mut expected = original;
        expected["revision"] = json!(3);
        assert_eq!(w.doc(), expected);
        assert_eq!(w.recovery()?, Some(expected.clone()));
        assert_eq!(storage::read(&path)?, disk);
        w.call(json!({"action":"undo"}))?;
        let mut changed = changed;
        changed["revision"] = json!(4);
        assert_eq!(w.doc(), changed);
        w.call(json!({"action":"redo"}))?;
        expected["revision"] = json!(5);
        assert_eq!(w.doc(), expected);
        assert_eq!(storage::read(&path)?, disk);
        Ok(())
    }
    #[test]
    fn restoration_after_ordinary_edits_and_navigating_pages() -> Res<()> {
        let scratch = Scratch::new();
        let mut w = Workspace::new(&scratch.0)?;
        let first = w.active_page_id().to_owned();
        w.call(json!({"action":"page","kind":"duplicate","revision":0,"name":"画板 B"}))?;
        let original = w.doc();
        let key = w.mark_version("多图")?;
        rename(&mut w, "临时标题")?;
        w.call(json!({"action":"page","kind":"switch","revision":2,"id":first}))?;
        w.restore_version(&key, 2, &first)?;
        assert_eq!(w.active_page_id(), original["boards"][0]["id"]);
        w.call(json!({"action":"page","kind":"switch","revision":3,"id":first}))?;
        w.call(json!({"action":"undo"}))?;
        assert_eq!(w.active_page_id(), first);
        assert_eq!(w.doc()["title"], "临时标题");
        w.call(json!({"action":"redo"}))?;
        assert_eq!(w.doc()["title"], original["title"]);
        Ok(())
    }
    #[test]
    fn interrupted_or_tampered_versions_are_never_loaded() -> Res<()> {
        let scratch = Scratch::new();
        let mut w = Workspace::new(&scratch.0)?;
        let key = w.mark_version("初稿")?;
        let file = entries(&w.version_dir()?)?.pop().unwrap().file;
        rename(&mut w, "现稿")?;
        let before = w.doc();
        let page = w.active_page_id().to_owned();
        fs::write(file, b"incomplete").unwrap();
        assert!(w.restore_version(&key, 1, &page).is_err());
        assert!(w.mark_version("../not a version").is_err());
        assert!(w.read_version("../../other").is_err());
        assert_eq!(w.doc(), before);
        assert_eq!(w.recovery()?, Some(before));
        assert_eq!(w.versions()?.as_array().unwrap().len(), 1);
        Ok(())
    }
    #[test]
    fn first_overwrite_preserves_original_and_repeats_are_deduplicated() -> Res<()> {
        let scratch = Scratch::new();
        let path = scratch.0.join("old.scidraw");
        let mut w = Workspace::new(&scratch.0)?;
        let original = w.doc();
        storage::save(&path, &storage::encode(&original)?, None)?;
        w.open(&path)?;
        rename(&mut w, "终稿")?;
        w.save(&path)?;
        w.save(&path)?;
        let entries = w.versions()?;
        assert_eq!(entries.as_array().unwrap().len(), 2);
        assert_eq!(
            w.read_version(entries[1]["id"].as_str().unwrap())?,
            original
        );
        w.blank(json!({"action":"new"}))?;
        assert!(w.versions()?.as_array().unwrap().is_empty());
        Ok(())
    }
    #[test]
    fn automatic_retention_never_evicts_a_named_version() -> Res<()> {
        let scratch = Scratch::new();
        let mut w = Workspace::new(&scratch.0)?;
        w.blank(json!({"action":"new"}))?;
        let key = w.mark_version("手动命名")?;
        for i in 0..AUTO_LIMIT + 2 {
            rename(&mut w, &format!("图 {i}"))?;
            let doc = w.doc();
            w.save_history(&doc, &storage::encode(&doc)?)?;
        }
        assert_eq!(w.versions()?.as_array().unwrap().len(), AUTO_LIMIT + 1);
        assert_eq!(w.read_version(&key)?["revision"], 0);
        Ok(())
    }
    #[test]
    fn invalid_recovery_is_preserved_before_the_next_edit() -> Res<()> {
        let scratch = Scratch::new();
        let mut w = Workspace::new(&scratch.0)?;
        let dir = scratch.0.join("Rust");
        for raw in ["{", "null", "{\"format\":\"scidraw\",\"revision\":1}"] {
            fs::write(dir.join("Recovery.json"), raw).unwrap();
            let (data, notice) = w.startup_draft()?;
            assert!(data.is_none() && notice.is_some());
            assert!(fs::read_dir(&dir).unwrap().flatten().any(|e| e
                .file_name()
                .to_string_lossy()
                .starts_with("Recovery-damaged-")
                && fs::read(e.path()).unwrap() == raw.as_bytes()));
        }
        rename(&mut w, "重新编辑")?;
        assert_eq!(w.startup_draft()?.0, Some(w.doc()));
        Ok(())
    }
}

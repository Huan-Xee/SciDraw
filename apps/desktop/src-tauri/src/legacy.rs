//! Read-only compatibility with earlier installations. Keep the old directory,
//! defaults prefix, bundle identifiers and file extensions here. Never use
//! these names to create a new document or modify the previous installation.
use crate::{storage, workspace::Workspace, Res};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const NAME: &str = "SFig";
pub const EDITOR: &str = "local.sfig.editor";
pub const PROJECT: &str = "sfig";
pub const PACK: &str = "sfigpack";
const RUST: &str = "local.sfig.editor.rust";

pub fn extension(ext: &str) -> Option<&'static str> {
    match ext {
        "scidraw" => Some(PROJECT),
        "scidrawpack" => Some(PACK),
        _ => None,
    }
}

fn directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
}

fn previous(root: &Path) -> Option<PathBuf> {
    // A QA or test workspace must never read the user's data.
    if root.file_name()? != "SciDraw" {
        return None;
    }
    let previous = root.with_file_name(NAME);
    directory(&previous).then_some(previous)
}

pub fn import_packs(root: &Path) -> Res<()> {
    let marker = root.join("Rust/.packs-imported");
    if marker.try_exists().map_err(|e| e.to_string())? {
        return Ok(());
    }
    let Some(source) = previous(root)
        .map(|p| p.join("Packs"))
        .filter(|p| directory(p))
    else {
        return Ok(());
    };
    // Copy only the validated data packages. The original archive bytes
    // determine the snapshot digest. Never replace an existing installation.
    for entry in fs::read_dir(source).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path
            .extension()
            .is_none_or(|s| !s.eq_ignore_ascii_case(PACK))
        {
            continue;
        }
        let Ok(bytes) = storage::read(&path) else {
            continue;
        };
        let Ok(item) = Workspace::inspect(&bytes) else {
            continue;
        };
        let Some(key) = item["key"].as_str() else {
            continue;
        };
        if path.file_stem().and_then(|s| s.to_str()) != Some(key) {
            continue;
        }
        let target = root.join("Packs").join(format!("{key}.scidrawpack"));
        if !target.try_exists().map_err(|e| e.to_string())? {
            storage::save(&target, &bytes, None)?;
        }
    }
    // The marker lives outside Packs. Once the copy has completed even
    // removing the last package should not reinstall anything on restart.
    storage::save(&marker, b"1", None)
}

pub struct Draft {
    pub doc: Value,
    marker: PathBuf,
}
impl Draft {
    fn read(root: &Path, path: &Path, identifier: &str) -> Option<Self> {
        // A terminal-launched Rust editor may not appear in Launch Services.
        // Only probe an existing lock and never create one in the old tree.
        let _lease = if identifier == RUST {
            let dir = path.parent()?;
            if !directory(dir) {
                return None;
            }
            let lock = dir.join(".workspace.lock");
            if lock.try_exists().ok()? {
                if !fs::symlink_metadata(&lock).ok()?.is_file() {
                    return None;
                }
                let file = fs::File::open(lock).ok()?;
                file.try_lock().ok()?;
                Some(file)
            } else {
                None
            }
        } else {
            None
        };
        let bytes = storage::read(path).ok()?;
        let digest = storage::digest(&bytes);
        let marker = root.join("Rust").join(format!(".recovered-{digest}"));
        if marker.exists() {
            return None;
        }
        Some(Self {
            doc: serde_json::from_slice(&bytes).ok()?,
            marker,
        })
    }

    pub fn restore(self, work: &mut Workspace) -> Res<()> {
        work.recover(self.doc)?;
        // Failure to remember the import may prompt again, but must not
        // prevent the user from saving the successfully restored document.
        if let Err(error) = storage::save(&self.marker, b"1", None) {
            eprintln!("SciDraw 无法记录恢复进度：{error}");
        }
        Ok(())
    }
}

pub fn drafts<'a>(
    root: &'a Path,
    closed: impl Fn(&str) -> bool + 'a,
) -> impl Iterator<Item = Draft> + 'a {
    let mut candidates = vec![
        (
            root.join("Recovery-Tauri.json"),
            "local.scidraw.editor.tauri",
        ),
        (root.join("Recovery.json"), "local.scidraw.editor"),
    ];
    if let Some(previous) = previous(root) {
        candidates.extend([
            (previous.join("Rust/Recovery.json"), RUST),
            (
                previous.join("Recovery-Tauri.json"),
                "local.sfig.editor.tauri",
            ),
            (previous.join("Recovery.json"), EDITOR),
        ]);
    }
    candidates
        .into_iter()
        .filter_map(move |(path, identifier)| {
            if !path.is_file() || !closed(identifier) {
                return None;
            }
            Draft::read(root, &path, identifier)
        })
}

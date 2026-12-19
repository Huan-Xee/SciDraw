use crate::{legacy, platform::MacServices, storage, Res};
use scidraw_document::Engine;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

pub const GEO: &[u8] = include_bytes!("../../../../resources/examples/geology.scidrawpack");
pub const PAPER: &[u8] = include_bytes!("../../../../resources/examples/paper-demo.scidrawpack");

fn has_extension(path: &Path, ext: &str) -> bool {
    path.extension()
        .is_some_and(|s| s.eq_ignore_ascii_case(ext))
}
pub fn is_project(path: &Path) -> bool {
    has_extension(path, "scidraw") || has_extension(path, legacy::PROJECT)
}
pub fn is_pack(path: &Path) -> bool {
    has_extension(path, "scidrawpack") || has_extension(path, legacy::PACK)
}

pub struct Workspace {
    engine: Engine<MacServices>,
    pub dirty: bool,
    pub history_warning: Option<String>,
    pub location: Option<PathBuf>,
    digest: Option<String>,
    recovery: PathBuf,
    packs_dir: PathBuf,
    packs: Vec<Value>,
    _lease: fs::File,
}

impl Workspace {
    pub fn new(root: &Path) -> Res<Self> {
        // Independent lock and journal for each generation. 0.3 can remain
        // open for side-by-side comparison without overwriting either draft.
        let session = root.join("Rust");
        let lease = storage::lease(&session)?;
        let recovery = session.join("Recovery.json");
        let packs_dir = root.join("Packs");
        storage::directory(&packs_dir)?;
        // A stale or inaccessible previous installation must not prevent
        // startup. Without a completion marker the next launch retries.
        if let Err(error) = legacy::import_packs(root) {
            eprintln!("SciDraw 未能完整导入旧插件：{error}");
        }
        let mut work = Self {
            _lease: lease,
            engine: Engine::new(MacServices::new(recovery.clone())?),
            dirty: false,
            history_warning: None,
            location: None,
            digest: None,
            recovery,
            packs_dir,
            packs: vec![],
        };
        work.refresh("init")?;
        Ok(work)
    }

    pub fn call(&mut self, input: Value) -> Res<Value> {
        let action = input["action"].as_str().unwrap_or_default();
        let edit = matches!(action, "edit" | "undo" | "redo" | "restoreVersion");
        let remote = action == "remote";
        let before = matches!(action, "remote" | "decide" | "page").then(|| self.revision());
        let result = self.engine.call(input);
        if !remote && result["status"] == "rejected" {
            return Err(result["message"]
                .as_str()
                .unwrap_or("无法完成操作。")
                .to_owned());
        }
        if edit || before.is_some_and(|r| r != self.revision()) {
            self.dirty = true
        }
        Ok(result)
    }
    pub fn doc(&mut self) -> Value {
        self.engine.call(json!({"action":"doc"}))
    }
    pub fn validate_version(&self, doc: Value) -> Res<Value> {
        self.engine.checked_project(doc)
    }
    pub fn active_document(&self) -> &Value {
        self.engine.active_document()
    }
    pub fn revision(&self) -> u64 {
        self.engine.revision()
    }
    pub fn active_page_id(&self) -> &str {
        self.engine.active_page_id()
    }
    pub fn state(&mut self) -> Res<Value> {
        let mut state = self.call(json!({"action":"state"}))?;
        state["filename"] = json!(self.location.as_deref().map(filename).unwrap_or_default());
        state["dirty"] = json!(self.dirty);
        state["cli"] = json!(scidraw_bridge::cli_path()?);
        state["installed"] = json!(self
            .packs
            .iter()
            .map(|pack| json!({"key":pack["key"],"name":pack["name"],"license":pack["license"]}))
            .collect::<Vec<_>>());
        Ok(state)
    }
    pub fn clear_recovery(&self) {
        let _ = fs::remove_file(&self.recovery);
    }
    pub fn recovery(&self) -> Res<Option<Value>> {
        if !self.recovery.try_exists().map_err(|e| e.to_string())? {
            return Ok(None);
        }
        Ok(Some(
            serde_json::from_slice(&storage::read(&self.recovery)?)
                .map_err(|_| "恢复记录无法解析，已保留原文件。")?,
        ))
    }
    // Never let a truncated journal lock the user out of the editor, or
    // let the next edit silently replace the unreadable original.
    pub fn startup_draft(&self) -> Res<(Option<Value>, Option<String>)> {
        let checked = self.recovery().and_then(|draft| {
            draft
                .map(|mut d| {
                    if d["format"] == "sfig" && d["schemaVersion"] == 1 {
                        d["format"] = "scidraw".into();
                    }
                    self.validate_version(d)
                })
                .transpose()
        });
        match checked {
            Ok(doc) => Ok((doc, None)),
            Err(problem) => {
                let file = self
                    .recovery
                    .with_file_name(format!("Recovery-damaged-{}.json", Uuid::new_v4()));
                fs::rename(&self.recovery, &file)
                    .map_err(|_| format!("恢复文件无法读取或另存。请保留原文件。{problem}"))?;
                Ok((None,Some(format!("恢复记录无法使用，原始数据已保留在 {}。可继续打开工程或查看历史版本。\n{problem}",file.display()))))
            }
        }
    }
    pub fn root(&self) -> &Path {
        self.packs_dir
            .parent()
            .expect("Packs belongs to the workspace")
    }
    pub fn save_location(&self) -> Option<&Path> {
        // Prompt for a new-format destination on the first save of an
        // imported project, leaving the old original readable by its editor.
        self.location
            .as_deref()
            .filter(|path| !has_extension(path, legacy::PROJECT))
    }
    pub fn recover(&mut self, mut doc: Value) -> Res<()> {
        if !doc.is_object() {
            return Err("恢复记录损坏。".into());
        }
        doc["documentId"] = json!(Uuid::new_v4());
        self.call(json!({"action":"open","doc":doc}))?;
        self.dirty = true;
        self.location = None;
        self.digest = None;
        let recovered = self.doc();
        storage::checkpoint(&self.recovery, &recovered)
    }
    pub fn open(&mut self, path: &Path) -> Res<()> {
        let data = storage::read(path)?;
        let doc = storage::decode(&data)?;
        self.call(json!({"action":"open","doc":doc}))?;
        self.location = Some(path.into());
        self.digest = Some(storage::digest(&data));
        self.dirty = false;
        self.clear_recovery();
        Ok(())
    }
    pub fn blank(&mut self, request: Value) -> Res<()> {
        self.call(request)?;
        self.location = None;
        self.digest = None;
        self.dirty = false;
        self.clear_recovery();
        Ok(())
    }
    pub fn save(&mut self, path: &Path) -> Res<()> {
        if has_extension(path, legacy::PROJECT) {
            return Err("旧工程已保留，请另存为 .scidraw 工程。".into());
        }
        let expected = if self.location.as_deref() == Some(path) {
            self.digest.clone()
        } else {
            storage::existing(path)?
        };
        let doc = self.doc();
        let data = storage::encode(&doc)?;
        self.history_warning = None;
        if self.location.as_deref() == Some(path) && self.dirty {
            if let Some(digest) = expected.as_deref() {
                self.history_warning = self.preserve_original(path, digest).err();
            }
        }
        storage::save(path, &data, expected.as_deref())?;
        if let Err(e) = self.save_history(&doc, &data) {
            self.history_warning = Some(e);
        }
        self.digest = Some(storage::digest(&data));
        self.location = Some(path.into());
        self.dirty = false;
        self.clear_recovery();
        Ok(())
    }
    pub fn export(&mut self, path: &Path, format: &str, ppi: u64, revision: u64) -> Res<()> {
        if self.revision() != revision {
            return Err("图稿已变化，请重新检查并导出。".into());
        }
        let expected = storage::existing(path)?;
        let scene = self.call(json!({"action":"scene"}))?;
        let data = scidraw_rendering::render(&scene, format, ppi)?;
        if self.revision() != revision {
            return Err("导出期间图稿已变化，请重新导出。".into());
        }
        storage::save(path, &data, expected.as_deref())
    }

    pub fn inspect(data: &[u8]) -> Res<Value> {
        scidraw_packages::inspect(data, scidraw_rendering::parse_svg)
    }
    fn refresh(&mut self, action: &str) -> Res<()> {
        let mut files = fs::read_dir(&self.packs_dir)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "scidrawpack"))
            .collect::<Vec<_>>();
        files.sort();
        let packs: Vec<Value> = files
            .into_iter()
            .filter_map(|path| {
                let item = Self::inspect(&storage::read(&path).ok()?).ok()?;
                (item["key"].as_str() == path.file_stem()?.to_str()).then_some(item)
            })
            .collect();
        self.call(json!({"action":action,"packs":packs}))?;
        self.packs = packs;
        Ok(())
    }
    pub fn install(&mut self, data: &[u8]) -> Res<()> {
        let item = Self::inspect(data)?;
        let key = item["key"].as_str().ok_or("插件缺少标识。")?;
        let path = self.packs_dir.join(format!("{key}.scidrawpack"));
        if path.try_exists().map_err(|e| e.to_string())? {
            let old = Self::inspect(&storage::read(&path)?)?;
            if old["digest"] != item["digest"] {
                return Err("同一插件版本的内容不同。请使用新版本号，已有安装保持不变。".into());
            }
        } else {
            storage::save(&path, data, None)?
        }
        self.refresh("plugins")
    }
    pub fn remove(&mut self, key: &str) -> Res<()> {
        let item = self
            .packs
            .iter()
            .find(|p| p["key"] == key)
            .ok_or("插件未安装。")?;
        let path = self.packs_dir.join(format!("{key}.scidrawpack"));
        if Self::inspect(&storage::read(&path)?)?["digest"] != item["digest"] {
            return Err("插件已变化，未卸载。".into());
        }
        fs::remove_file(path).map_err(|e| e.to_string())?;
        self.refresh("plugins")
    }
}
pub fn filename(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("scidraw-work-{}", Uuid::new_v4())))
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn sample(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../resources/examples")
            .join(name)
    }
    #[test]
    fn previous_projects_load_and_render_in_rust_after_native_save() -> Res<()> {
        let dir = Scratch::new();
        let mut work = Workspace::new(&dir.0)?;
        for name in [
            "minimal.scidraw",
            "geology.scidraw",
            "gallery.scidraw",
            "branch.scidraw",
            "handoff.scidraw",
        ] {
            work.open(&sample(name))?;
            let doc = work.doc();
            let path = dir.0.join(name);
            work.save(&path)?;
            work.open(&path)?;
            assert_eq!(doc, work.doc());
            for fmt in ["svg", "pdf", "png"] {
                let export = path.with_extension(fmt);
                assert!(work.export(&export, fmt, 300, work.revision() + 1).is_err());
                assert!(!export.exists());
                work.export(&export, fmt, 300, work.revision())?;
                let data = fs::read(&export).unwrap();
                match fmt {
                    "svg" => assert!(String::from_utf8(data).unwrap().contains("<svg")),
                    "pdf" => assert!(data.starts_with(b"%PDF")),
                    _ => assert!(data.starts_with(b"\x89PNG")),
                }
            }
        }
        Ok(())
    }
    #[test]
    fn imported_pack_survives_restart_and_detached_snapshot() -> Res<()> {
        let dir = Scratch::new();
        let mut work = Workspace::new(&dir.0)?;
        work.install(GEO)?;
        work.install(GEO)?;
        work.install(PAPER)?;
        assert!(work
            .install(&storage::read(&sample("geology-invalid.scidrawpack"))?)
            .is_err());
        drop(work);
        let mut work = Workspace::new(&dir.0)?;
        assert_eq!(work.state()?["installed"].as_array().unwrap().len(), 2);
        work.open(&sample("geology.scidraw"))?;
        let scene = work.call(json!({"action":"scene"}))?;
        work.remove("org.example.geology@1.0.0")?;
        assert_eq!(work.call(json!({"action":"scene"}))?, scene);
        work.install(GEO)?;
        assert_eq!(work.call(json!({"action":"scene"}))?, scene);
        Ok(())
    }
    #[test]
    fn restart_does_not_overwrite_legacy_checkpoint() -> Res<()> {
        let dir = Scratch::new();
        let mut work = Workspace::new(&dir.0)?;
        let previous = dir.0.join("Recovery.json");
        let original = work.doc();
        storage::checkpoint(&previous, &original)?;
        let bytes = storage::read(&previous)?;
        legacy::drafts(&dir.0, |_| true)
            .next()
            .unwrap()
            .restore(&mut work)?;
        assert_ne!(original["documentId"], work.doc()["documentId"]);
        work.clear_recovery();
        assert_eq!(storage::read(&previous)?, bytes);
        assert!(legacy::drafts(&dir.0, |_| true).next().is_none());
        Ok(())
    }
    #[test]
    fn migration_preserves_verified_archives_and_respects_removal() -> Res<()> {
        let dir = Scratch::new();
        let old = dir.0.join(legacy::NAME).join("Packs");
        let root = dir.0.join("SciDraw");
        storage::directory(&old)?;
        let key = "org.example.geology@1.0.0";
        let source = old.join(format!("{key}.{}", legacy::PACK));
        storage::save(&source, GEO, None)?;
        storage::save(&old.join(format!("mismatched.{}", legacy::PACK)), GEO, None)?;
        storage::save(
            &old.join(format!("invalid.{}", legacy::PACK)),
            b"invalid",
            None,
        )?;
        let mut work = Workspace::new(&root)?;
        let target = work.packs_dir.join(format!("{key}.scidrawpack"));
        assert!(is_pack(&target) && is_pack(&source));
        assert_eq!(storage::read(&target)?, GEO);
        assert_eq!(fs::read_dir(&work.packs_dir).unwrap().count(), 1);
        assert_eq!(work.state()?["installed"][0]["key"], key);
        work.remove(key)?;
        drop(work);
        let work = Workspace::new(&root)?;
        assert!(work.packs.is_empty());
        assert_eq!(storage::read(&source)?, GEO);
        Ok(())
    }
    #[test]
    fn previous_drafts_require_closed_editor_and_never_replace_original() -> Res<()> {
        let dir = Scratch::new();
        let old = dir.0.join(legacy::NAME);
        let session = old.join("Rust");
        let root = dir.0.join("SciDraw");
        let mut work = Workspace::new(&root)?;
        let mut doc = work.doc();
        doc["format"] = json!(legacy::PROJECT);
        let lock = storage::lease(&session)?;
        let path = session.join("Recovery.json");
        storage::checkpoint(&path, &doc)?;
        let bytes = storage::read(&path)?;
        assert!(legacy::drafts(&root, |_| true).next().is_none());
        drop(lock);
        assert!(legacy::drafts(&root, |_| false).next().is_none());
        let draft = legacy::drafts(&root, |_| true).next().unwrap();
        draft.restore(&mut work)?;
        assert_eq!(work.doc()["format"], "scidraw");
        assert_eq!(work.doc()["nodes"], doc["nodes"]);
        assert_ne!(work.doc()["documentId"], doc["documentId"]);
        assert_eq!(work.recovery()?, Some(work.doc()));
        assert!(work.dirty && work.location.is_none());
        assert_eq!(storage::read(&path)?, bytes);
        assert!(legacy::drafts(&root, |_| true).next().is_none());
        doc["title"] = json!("下一版");
        for filename in ["Rust/Recovery.json", "Recovery-Tauri.json", "Recovery.json"] {
            storage::checkpoint(&old.join(filename), &doc)?;
        }
        assert_eq!(legacy::drafts(&root, |_| true).count(), 3);
        Ok(())
    }
    #[test]
    fn imported_project_defaults_to_save_as() -> Res<()> {
        let dir = Scratch::new();
        let mut work = Workspace::new(&dir.0)?;
        let source = dir
            .0
            .join("old")
            .with_extension(legacy::PROJECT.to_ascii_uppercase());
        let mut doc = work.doc();
        doc["format"] = json!(legacy::PROJECT);
        let bytes = storage::encode(&doc)?;
        storage::save(&source, &bytes, None)?;
        let target = dir.0.join("new.scidraw");
        assert!(is_project(&source) && is_project(&target));
        work.open(&source)?;
        assert!(work.save_location().is_none());
        assert!(work.save(&source).is_err());
        work.save(&target)?;
        assert_eq!(work.save_location(), Some(target.as_path()));
        assert_eq!(storage::read(&source)?, bytes);
        let saved = storage::decode(&storage::read(&target)?)?;
        assert_eq!(saved["format"], "scidraw");
        assert_eq!(saved["nodes"], doc["nodes"]);
        Ok(())
    }
    #[test]
    fn recovery_is_independent_and_rejects_conflicting_saves() -> Res<()> {
        let dir = Scratch::new();
        let mut work = Workspace::new(&dir.0)?;
        let doc = work.doc();
        let id = work.state()?["selected"][0].clone();
        let edit = json!({"action":"edit","revision":0,"ops":[{"op":"node.setParams","id":id,"patch":{"highlight":10}}]});
        work.call(edit)?;
        let saved = work.doc();
        assert!(work.dirty);
        assert_eq!(work.recovery()?, Some(saved.clone()));
        work.call(json!({"action":"undo"}))?;
        work.call(json!({"action":"redo"}))?;
        assert_eq!(work.doc()["nodes"], saved["nodes"]);
        drop(work);
        let mut work = Workspace::new(&dir.0)?;
        work.recover(work.recovery()?.unwrap())?;
        assert_ne!(work.doc()["documentId"], doc["documentId"]);
        assert_eq!(work.doc()["nodes"], saved["nodes"]);
        assert!(work.dirty && work.location.is_none());
        let path = dir.0.join("recovered.scidraw");
        work.save(&path)?;
        assert!(work.recovery()?.is_none());
        fs::write(&path, b"external").unwrap();
        assert!(work.save(&path).is_err());
        assert_eq!(storage::read(&path)?, b"external");
        Ok(())
    }
}

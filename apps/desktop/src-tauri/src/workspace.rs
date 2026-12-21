#[path = "agent.rs"]
mod agent;
use crate::{language::Language, legacy, storage, Res};
use scidraw_document::{Engine, Services};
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

pub struct DocumentServices {
    recovery: storage::Recovery,
}
impl DocumentServices {
    pub fn new(recovery: PathBuf) -> Res<Self> {
        Ok(Self {
            recovery: storage::Recovery::new(recovery),
        })
    }
}
impl Services for DocumentServices {
    fn journal(&self, doc: &Value) -> bool {
        self.recovery.commit(None, doc).is_ok()
    }
    fn try_journal(&self, previous: Option<&Value>, doc: &Value) -> Res<()> {
        self.recovery.commit(previous, doc)
    }
    fn check(&self, scene: &Value) -> Value {
        scidraw_rendering::check(scene)
    }
}

pub struct Workspace {
    engine: Engine<DocumentServices>,
    grants: std::collections::HashMap<String, agent::Grant>,
    language: Language,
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
    #[cfg(test)]
    pub fn new(root: &Path) -> Res<Self> {
        Self::localized(root, Language("zh-CN"), None)
    }
    pub fn set_language(&mut self, language: Language) {
        self.language = language;
        self.engine
            .set_default_labels(language.0, language.labels());
    }
    pub fn localized(root: &Path, language: Language, blank_size: Option<[f64; 2]>) -> Res<Self> {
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
            grants: Default::default(),
            _lease: lease,
            language,
            engine: Engine::new(DocumentServices::new(recovery.clone())?),
            dirty: false,
            history_warning: None,
            location: None,
            digest: None,
            recovery,
            packs_dir,
            packs: vec![],
        };
        work.set_language(language);
        // Pick the initial document before the first projection. Do not use
        // blank() here: replacing an open document discards its recovery file.
        let mut init = json!({"action":"init"});
        if let Some([width, height]) = blank_size {
            init["blank"] = json!({"width":width,"height":height});
        }
        work.refresh(init)?;
        Ok(work)
    }

    pub fn call(&mut self, input: Value) -> Res<Value> {
        let action = input["action"].as_str().unwrap_or_default();
        if action == "remote" {
            return Ok(self.route_agent(input));
        }
        let edit = matches!(action, "edit" | "undo" | "redo" | "restoreVersion");
        let before = matches!(action, "decide" | "page").then(|| self.revision());
        let prune = matches!(
            action,
            "bridge" | "deny" | "new" | "open" | "page" | "restoreVersion" | "undo" | "redo"
        );
        let result = self.engine.call(input);
        if prune {
            self.prune_grants();
        }
        if result["status"] == "rejected" {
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
    pub fn awaiting_pairing(&self, client: &str) -> bool {
        self.engine.awaiting_pairing(client)
    }
    pub fn revision(&self) -> u64 {
        self.engine.revision()
    }
    pub fn active_page_id(&self) -> &str {
        self.engine.active_page_id()
    }
    pub fn selection_delta(&mut self) -> Value {
        let mut state = self.engine.selection_delta();
        self.describe_grants(&mut state);
        state
    }
    pub fn expire_access(&mut self) -> bool {
        let changed = self.engine.expire_access();
        if changed {
            self.prune_grants();
        }
        changed
    }
    pub fn state(&mut self) -> Res<Value> {
        let mut state = self.call(json!({"action":"state"}))?;
        state["canRepeat"] = self.engine.can_repeat().into();
        self.describe_grants(&mut state);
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
        storage::clear_recovery(&self.recovery)
    }
    pub fn recovery(&self) -> Res<Option<Value>> {
        storage::read_recovery(&self.recovery)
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
                if let Some(log) = storage::quarantine_delta(&self.recovery)? {
                    if let Ok(Some(doc)) = self.recovery() {
                        if let Ok(valid) = self.validate_version(doc) {
                            return Ok((
                                Some(valid),
                                Some(self.language.format(
                                    "最近的增量损坏，已保留在 {0}。可恢复至最近的完整检查点。",
                                    &[&log.to_string_lossy()],
                                )),
                            ));
                        }
                    }
                }
                let file = self
                    .recovery
                    .with_file_name(format!("Recovery-damaged-{}.json", Uuid::new_v4()));
                fs::rename(&self.recovery, &file).map_err(|_| {
                    self.language.format(
                        "恢复文件无法读取或另存。请保留原文件。{0}",
                        &[self.language.tr(&problem)],
                    )
                })?;
                Ok((None,Some(self.language.format("恢复记录无法使用，原始数据已保留在 {0}。可继续打开工程或查看历史版本。\n{1}", &[&file.to_string_lossy(), self.language.tr(&problem)]))))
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
        if request["demo"] == "structure" {
            // Only the explicit New command reaches this point, after the
            // ordinary unsaved-work confirmation. Never bind to the example.
            let bytes: &[u8] = match self.language.0 {
                "zh-CN" => {
                    include_bytes!("../../../../resources/examples/structure-85.zh-CN.scidraw")
                }
                _ => include_bytes!("../../../../resources/examples/structure-85.en.scidraw"),
            };
            let mut doc = storage::decode(bytes)?;
            doc["documentId"] = json!(Uuid::new_v4());
            doc["revision"] = json!(0);
            self.call(json!({"action":"open","doc":doc}))?;
        } else {
            self.call(request)?;
        }
        self.location = None;
        self.digest = None;
        self.dirty = false;
        self.clear_recovery();
        Ok(())
    }
    /// Leave the current file, grant, undo stack and journal untouched.
    /// The fork starts its own history when opened and saved.
    pub fn fork(&mut self, path: &Path) -> Res<()> {
        if !has_extension(path, "scidraw") || self.location.as_deref() == Some(path) {
            return Err("请为独立副本选择新的 .scidraw 文件名。".into());
        }
        let mut doc = self.doc();
        doc["documentId"] = json!(Uuid::new_v4());
        doc["revision"] = json!(0);
        let data = storage::encode(&doc)?;
        storage::save(path, &data, None)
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
        self.saved(path, &doc, &data);
        Ok(())
    }
    fn saved(&mut self, path: &Path, doc: &Value, data: &[u8]) {
        if let Err(e) = self.save_history(doc, data) {
            self.history_warning = Some(e);
        }
        self.digest = Some(storage::digest(data));
        self.location = Some(path.into());
        self.dirty = false;
        self.clear_recovery();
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
    fn refresh(&mut self, mut request: Value) -> Res<()> {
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
        request["packs"] = json!(packs);
        self.call(request)?;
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
        self.refresh(json!({"action":"plugins"}))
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
        self.refresh(json!({"action":"plugins"}))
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
    #[test]
    fn structure_copies_match_their_previews_and_start_unbound() -> Res<()> {
        for (code, svg) in [
            (
                "zh-CN",
                include_str!("../../src/editor/structure-85.zh-CN.svg"),
            ),
            ("en", include_str!("../../src/editor/structure-85.en.svg")),
        ] {
            let dir = Scratch::new();
            let mut work = Workspace::localized(&dir.0, Language(code), None)?;
            let path = dir.0.join("original.scidraw");
            work.save(&path)?;
            let source = fs::read(&path).unwrap();
            let new = json!({"action":"new","demo":"structure"});
            work.blank(new.clone())?;
            let first = work.doc();
            assert_eq!(first["nodes"].as_array().unwrap().len(), 10);
            assert_eq!(first["edges"].as_array().unwrap().len(), 5);
            assert_eq!(first["boards"][0]["widthMm"], 85);
            assert_eq!(
                first["nodes"][0]["params"],
                json!({"count":25,"highlight":12})
            );
            assert_eq!(work.revision(), 0);
            assert!(!work.dirty && work.location.is_none() && work.digest.is_none());
            assert_eq!(work.state()?["undo"], false);
            let scene = work.call(json!({"action":"scene"}))?;
            assert_eq!(
                scidraw_rendering::render(&scene, "svg", 300)?,
                svg.as_bytes()
            );
            let report =
                scidraw_rendering::preflight(&scene, &json!({"widthMm":85,"format":"png"}))?;
            assert_eq!(report["minFont"], 8.0);
            assert_eq!(report["issues"], json!([]));
            let legend = &first["nodes"][9]["id"];
            work.call(json!({"action":"edit","revision":0,"ops":[
                {"op":"node.setText","id":legend,"text":"14–25"}
            ]}))?;
            assert!(work.dirty);
            let copy = dir.0.join("copy.scidraw");
            work.save(&copy)?;
            work.blank(new)?;
            let second = work.doc();
            assert_ne!(first["documentId"], second["documentId"]);
            assert_eq!(first["nodes"], second["nodes"]);
            assert_eq!(fs::read(&path).unwrap(), source);
            work.open(&copy)?;
            assert_eq!(work.doc()["nodes"][9]["params"]["text"], "14–25");
        }
        Ok(())
    }

    #[test]
    fn blank_start_uses_saved_size_and_preserves_unopened_recovery() -> Res<()> {
        let dir = Scratch::new();
        let mut sample = Workspace::new(&dir.0)?;
        let original = sample.doc();
        storage::checkpoint(&sample.recovery, &original)?;
        let bytes = fs::read(&sample.recovery).unwrap();
        drop(sample);

        let language = Language("fr");
        let mut work = Workspace::localized(&dir.0, language, Some([85.5, 110.]))?;
        let doc = work.doc();
        assert_eq!(doc["title"], language.tr("未命名图稿"));
        assert_eq!(doc["nodes"], json!([]));
        assert_eq!(doc["boards"][0]["widthMm"], 85.5);
        assert_eq!(doc["boards"][0]["heightMm"], 110);
        assert_eq!(work.revision(), 0);
        assert!(!work.dirty && work.location.is_none());
        let (draft, warning) = work.startup_draft()?;
        assert_eq!(warning, None);
        assert_eq!(fs::read(&work.recovery).unwrap(), bytes);
        work.recover(draft.unwrap())?;
        assert!(work.dirty);
        let recovered = work.doc();
        assert_ne!(recovered["documentId"], original["documentId"]);
        assert_eq!(recovered["nodes"], original["nodes"]);
        assert_eq!(recovered["boards"], original["boards"]);
        Ok(())
    }

    #[test]
    fn new_defaults_follow_language_but_artwork_and_exports_keep_their_text() -> Res<()> {
        for (code, _) in crate::language::LANGUAGES {
            let dir = Scratch::new();
            let lang = Language::parse(code).unwrap();
            let mut work = Workspace::localized(&dir.0, lang, None)?;
            let initial = work.doc();
            assert_eq!(initial["title"], lang.tr("多起点预测 · 采样区间"));
            assert_eq!(
                initial["nodes"][0]["params"]["text"],
                lang.tr("多起点预测的共享区间")
            );
            let strip = &initial["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|n| n["type"] == "core.strip")
                .unwrap()["params"];
            if code == "zh-CN" {
                assert_eq!(strip, &json!({"count":25,"highlight":12}));
            } else {
                assert_eq!(strip["labelLocale"], code);
            }
            let scene = work.call(json!({"action":"scene"}))?;
            let dest = dir.0.join("localized.scidraw");
            work.save(&dest)?;
            work.set_language(Language("fr"));
            assert_eq!(work.doc(), initial);
            work.open(&dest)?;
            assert_eq!(work.doc(), initial);
            assert_eq!(work.call(json!({"action":"scene"}))?, scene);
            work.blank(json!({"action":"new","title":"未命名图稿"}))?;
            work.call(
                json!({"action":"edit","label":"original","revision":0,"ops":[
                    {"op":"node.create","type":"core.text","params":{"text":"双击编辑文字"}},
                    {"op":"node.create","type":"core.text"},
                    {"op":"node.create","type":"core.lib-diamond"},
                    {"op":"node.create","type":"core.strip"},
                    {"op":"node.create","type":"core.strip","params":strip}
                ]}),
            )?;
            let changed = work.doc();
            assert_eq!(changed["title"], "未命名图稿");
            assert_eq!(changed["nodes"][0]["params"]["text"], "双击编辑文字");
            assert_eq!(
                changed["nodes"][1]["params"]["text"],
                "Double-cliquez pour modifier le texte"
            );
            assert_eq!(changed["nodes"][2]["name"], "Losange");
            assert_eq!(changed["nodes"][3]["params"]["labelLocale"], "fr");
            assert_eq!(&changed["nodes"][4]["params"], strip);
        }
        Ok(())
    }

    #[test]
    fn independent_copy_keeps_all_pages_and_leaves_dirty_original_and_history_alone() -> Res<()> {
        let dir = Scratch::new();
        let mut work = Workspace::new(&dir.0)?;
        let source = dir.0.join("source.scidraw");
        let copy = dir.0.join("branch.scidraw");
        work.save(&source)?;
        work.call(json!({"action":"page","kind":"duplicate","revision":0,"name":"画板 B"}))?;
        let base = work.doc();
        let before = work.versions()?;
        work.fork(&copy)?;
        assert!(work.fork(&source).is_err() && work.fork(&copy).is_err());
        assert_eq!(work.versions()?, before);
        assert!(work.dirty);
        assert_eq!(work.doc(), base);
        assert_eq!(work.recovery()?.unwrap(), base);
        assert_eq!(work.location.as_deref(), Some(source.as_path()));
        let mut branch = storage::decode(&storage::read(&copy)?)?;
        assert_ne!(branch["documentId"], base["documentId"]);
        assert_eq!(branch["revision"], 0);
        for key in ["documentId", "revision"] {
            branch[key] = base[key].clone();
        }
        assert_eq!(branch, base);
        work.save(&source)?;
        work.open(&copy)?;
        assert_eq!(work.versions()?, json!([]));
        Ok(())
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
    fn pack_versions_are_independent_and_collisions_do_not_change_the_registry() -> Res<()> {
        let dir = Scratch::new();
        let mut work = Workspace::new(&dir.0)?;
        let original = Workspace::inspect(GEO)?;
        let key = original["key"].as_str().unwrap();
        let parts = &original["contributes"][0]["definition"]["parts"];
        assert!(work.packs.is_empty());
        assert_eq!(parts.as_array().unwrap().len(), 4);
        assert_eq!(parts[0]["w"], 17.5);
        assert_eq!(parts[0]["sw"], 0.3);
        assert_eq!(parts[1]["fill"], "#B9CCD6");
        let mut files = scidraw_archive::unpack(GEO)?;
        work.install(GEO)?;
        work.install(&scidraw_archive::pack(&files)?)?;
        assert_eq!(work.packs.len(), 1);

        let mut manifest = scidraw_archive::object(&files["manifest.json"])?;
        manifest["name"] = json!("修改后的示例");
        files.insert(
            "manifest.json".into(),
            serde_json::to_vec(&manifest).unwrap(),
        );
        assert!(work.install(&scidraw_archive::pack(&files)?).is_err());
        assert_eq!(work.packs, std::slice::from_ref(&original));

        manifest["version"] = json!("1.0.1");
        files.insert(
            "manifest.json".into(),
            serde_json::to_vec(&manifest).unwrap(),
        );
        work.install(&scidraw_archive::pack(&files)?)?;
        assert!(work.remove("../x").is_err());
        drop(work);
        let mut restarted = Workspace::new(&dir.0)?;
        assert_eq!(restarted.packs.len(), 2);
        assert_eq!(restarted.packs[0], original);
        restarted.remove(key)?;
        let next = "org.example.geology@1.0.1";
        assert_eq!(restarted.packs[0]["key"], next);
        restarted.install(GEO)?;
        restarted.remove(next)?;
        assert_eq!(restarted.packs, std::slice::from_ref(&original));
        restarted.remove(key)?;
        assert!(restarted.packs.is_empty());
        Ok(())
    }

    #[test]
    fn template_survives_removal_and_becomes_editable_after_reinstall() -> Res<()> {
        let dir = Scratch::new();
        let mut work = Workspace::new(&dir.0)?;
        work.install(GEO)?;
        work.blank(json!({"action":"new","title":"地层与采样区间","width":156,"height":48}))?;
        work.call(json!({"action":"edit","revision":0,"ops":[
            {"op":"template.insert","type":"org.example.geology@1.0.0/sampling"}
        ]}))?;
        let doc = work.doc();
        let strip = &doc["nodes"][1]["id"];
        let original = work.call(json!({"action":"scene"}))?;
        let verify_cells = |scene: &Value, dark: usize| {
            let cells: Vec<_> = scene["parts"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|part| &part["id"] == strip)
                .collect();
            assert_eq!(cells.len(), 25);
            assert_eq!(cells[0]["w"], 2.7);
            assert!(cells[..25 - dark].iter().all(|p| p["fill"] != "#215B9C"));
            assert!(cells[25 - dark..].iter().all(|p| p["fill"] == "#215B9C"));
        };
        verify_cells(&original, 12);
        assert_eq!(original["parts"][0]["d"], "M 34 24 L 56 24");
        let path = dir.0.join("geology.scidraw");
        work.save(&path)?;
        work.remove("org.example.geology@1.0.0")?;
        drop(work);

        let mut work = Workspace::new(&dir.0)?;
        work.open(&path)?;
        assert_eq!(work.doc(), doc);
        assert_eq!(work.call(json!({"action":"scene"}))?, original);
        let svg = dir.0.join("geology.svg");
        work.export(&svg, "svg", 600, work.revision())?;
        assert!(fs::read_to_string(svg).unwrap().contains("#B9CCD6"));
        let edit = |work: &mut Workspace, op: Value| {
            work.call(json!({"action":"edit","revision":work.revision(),"ops":[op]}))
        };
        let change = json!({"op":"node.setParams","id":strip,"patch":{"highlight":10}});
        assert!(edit(&mut work, change.clone())
            .unwrap_err()
            .contains("插件"));
        assert!(!work.dirty);
        edit(
            &mut work,
            json!({"op":"node.create","type":"core.text","params":{"text":"注释"},"atMm":[65,5]}),
        )?;
        work.call(json!({"action":"undo"}))?;
        assert_eq!(work.call(json!({"action":"scene"}))?, original);

        work.install(GEO)?;
        edit(&mut work, change)?;
        verify_cells(&work.call(json!({"action":"scene"}))?, 10);
        let committed = work.doc();
        assert!(edit(
            &mut work,
            json!({"op":"node.setParams","id":strip,"patch":{"count":8}})
        )
        .is_err());
        assert_eq!(work.doc(), committed);
        work.call(json!({"action":"undo"}))?;
        assert_eq!(work.call(json!({"action":"scene"}))?, original);
        Ok(())
    }

    fn authorize_preview(work: &mut Workspace) -> Res<Value> {
        work.call(json!({"action":"bridge","enabled":true}))?;
        let context = json!({"action":"remote","tool":"context","client":"test","args":{}});
        assert_eq!(work.call(context.clone())?["code"], "PAIRING_REQUIRED");
        work.call(json!({"action":"allow","client":"test","mode":"preview"}))?;
        let grant = work.call(context)?;
        assert_eq!(grant["permission"], "preview");
        Ok(grant)
    }

    #[test]
    fn approved_branch_preview_saves_and_reopens_with_its_connections() -> Res<()> {
        let dir = Scratch::new();
        let mut work = Workspace::new(&dir.0)?;
        work.blank(json!({"action":"new","title":"工况预测示意图"}))?;
        let context = authorize_preview(&mut work)?;
        let mut request = scidraw_archive::object(&storage::read(&sample("branch-preview.json"))?)?;
        request["documentId"] = context["documentId"].clone();
        request["baseRevision"] = context["revision"].clone();
        request["scope"]["boardId"] = context["board"]["id"].clone();
        request["scope"]["selectionVersion"] = context["selectionVersion"].clone();
        let pending =
            work.call(json!({"action":"remote","client":"test","tool":"change","args":request}))?;
        assert_eq!(pending["status"], "pending", "{pending}");
        assert_eq!(work.revision(), 0);
        assert!(!work.dirty);
        assert!(work.recovery()?.is_none());
        let approved = work.call(json!({"action":"decide","client":"test","requestId":request["requestId"],"accept":true}))?;
        assert_eq!(approved["status"], "committed");
        let branch = work.doc();
        assert_eq!(branch["nodes"].as_array().unwrap().len(), 5);
        assert_eq!(branch["edges"].as_array().unwrap().len(), 5);
        let path = dir.0.join("branch.scidraw");
        work.save(&path)?;
        drop(work);
        let mut reopened = Workspace::new(&dir.0)?;
        reopened.open(&path)?;
        assert_eq!(reopened.doc(), branch);
        Ok(())
    }

    #[test]
    fn recovery_after_disk_conflict_excludes_unapproved_edits_and_grants() -> Res<()> {
        let dir = Scratch::new();
        let mut work = Workspace::new(&dir.0)?;
        let path = dir.0.join("conflict.scidraw");
        work.blank(json!({"action":"new"}))?;
        work.save(&path)?;
        work.call(json!({"action":"edit","revision":0,"ops":[{"op":"node.create","type":"core.strip","atMm":[30,40]}]}))?;
        work.save(&path)?;
        work.open(&path)?;
        assert_eq!(work.revision(), 1);
        let id = work.doc()["nodes"][0]["id"].clone();
        let highlight = |n| json!({"op":"node.setParams","id":id,"patch":{"highlight":n}});
        work.call(json!({"action":"edit","revision":1,"ops":[highlight(10)]}))?;
        work.call(json!({"action":"select","ids":[id]}))?;
        let mut committed = work.doc();
        let grant = authorize_preview(&mut work)?;
        let pending = work.call(json!({"action":"remote","client":"test","tool":"change","args":{
            "apiVersion":1,"requestId":"unconfirmed","mode":"preview","scope":grant["scope"],
            "documentId":grant["documentId"],"baseRevision":grant["revision"],"ops":[highlight(9)]
        }}))?;
        assert_eq!(pending["status"], "pending", "{pending}");
        assert_eq!(work.recovery()?.as_ref(), Some(&committed));
        let other = storage::read(&sample("minimal.scidraw"))?;
        fs::write(&path, &other).unwrap();
        assert!(work.save(&path).is_err());
        assert!(work.dirty);
        assert_eq!(storage::read(&path)?, other);
        drop(work);
        let mut restarted = Workspace::new(&dir.0)?;
        let (draft, warning) = restarted.startup_draft()?;
        assert!(warning.is_none());
        restarted.recover(draft.unwrap())?;
        let state = restarted.state()?;
        assert!(restarted.dirty && restarted.location.is_none());
        assert_eq!(state["enabled"], false);
        for field in ["access", "pending", "proposals"] {
            assert_eq!(state[field], json!([]));
        }
        assert_ne!(state["doc"]["documentId"], committed["documentId"]);
        committed["documentId"] = state["doc"]["documentId"].clone();
        assert_eq!(restarted.doc(), committed);
        assert_eq!(storage::read(&path)?, other);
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

    #[test]
    fn reject_an_unsavable_single_board_before_journal_or_revision_change() -> Res<()> {
        let tmp = Scratch::new();
        let mut w = Workspace::new(&tmp.0)?;
        let mut d = storage::decode(&storage::read(&sample("geology.scidraw"))?)?;
        let proto = d["nodes"][0].clone();
        d["edges"] = json!([]);
        d["boards"][0]["widthMm"] = 1000.into();
        d["boards"][0]["heightMm"] = 1000.into();
        d["nodes"] = json!([]);
        d["order"] = json!([]);
        for i in 0..995 {
            let mut node = proto.clone();
            let key = format!("layer{i}");
            node["id"] = key.clone().into();
            node["snapshotRef"] = format!("snapshots/{key}.json").into();
            node["frameMm"]["x"] = (2 + i % 32 * 30).into();
            node["frameMm"]["y"] = (2 + i / 32 * 30).into();
            d["nodes"].as_array_mut().unwrap().push(node);
            d["order"].as_array_mut().unwrap().push(key.into());
        }
        w.call(json!({"action":"open","doc":d}))?;
        let op = json!([{"op":"group.duplicate","ids":["layer0"]}]);
        w.call(json!({"action":"edit","revision":w.revision(),"ops":op}))?;
        let before = w.doc();
        assert!(before.get("pages").is_none());
        assert_eq!(before["nodes"].as_array().unwrap().len(), 996);
        let err = w
            .call(json!({"action":"edit","revision":w.revision(),"ops":op}))
            .unwrap_err();
        assert!(err.contains("996"), "{err}");
        assert_eq!(w.doc(), before);
        assert_eq!(w.recovery()?.unwrap(), before);
        let out = tmp.0.join("boundary.scidraw");
        w.save(&out)?;
        assert_eq!(storage::decode(&storage::read(&out)?)?, before);
        Ok(())
    }

    #[test]
    fn atomic_delta_restarts_with_all_pages_and_falls_back_on_corruption() -> Res<()> {
        let dir = Scratch::new();
        let mut work = Workspace::new(&dir.0)?;
        work.call(json!({"action":"page","kind":"duplicate","revision":0,"name":"Second"}))?;
        let base = work.doc();
        let backup = work.recovery.clone();
        let delta = backup.with_extension("delta");
        let archive = storage::read(&backup)?;
        let rename = |w: &mut Workspace, title: &str| {
            w.call(json!({"action":"edit","revision":w.revision(),"ops":[{"op":"document.rename","title":title}]}))
        };
        rename(&mut work, "Figure A")?;
        let first = work.doc();
        assert_eq!(storage::read(&backup)?, archive);
        assert!(storage::read(&delta)?.len() * 2 < archive.len());
        assert_eq!(work.recovery()?.unwrap(), first);
        rename(&mut work, "Figure B")?;
        work.call(json!({"action":"undo"}))?;
        assert_eq!(work.recovery()?.unwrap(), work.doc());
        work.call(json!({"action":"redo"}))?;
        let latest = work.doc();
        drop(work);
        let mut work = Workspace::new(&dir.0)?;
        let (draft, warning) = work.startup_draft()?;
        assert!(warning.is_none());
        assert_eq!(draft.unwrap(), latest);
        let mut partial = storage::read(&delta)?;
        partial.pop();
        fs::write(&delta, &partial).unwrap();
        let (draft, warning) = work.startup_draft()?;
        assert!(warning.is_some());
        assert_eq!(draft.unwrap(), base);
        assert!(!delta.exists());
        assert!(fs::read_dir(backup.parent().unwrap())
            .unwrap()
            .flatten()
            .any(|f| f
                .file_name()
                .to_string_lossy()
                .starts_with("Recovery-damaged-")
                && fs::read(f.path()).unwrap() == partial));
        work.recover(base)?;
        assert!(work.dirty);
        let rev = work.revision();
        rename(&mut work, "Stable")?;
        let stable = work.doc();
        fs::create_dir(&delta).unwrap();
        assert!(rename(&mut work, "Rejected").is_err());
        assert_eq!(work.doc(), stable);
        assert_eq!(work.revision(), rev + 1);
        fs::remove_dir(&delta).unwrap();
        assert_eq!(work.recovery()?.unwrap(), stable);
        work.save(&dir.0.join("recovered.scidraw"))?;
        assert!(!delta.exists() && !backup.exists());
        Ok(())
    }
}

#[cfg(test)]
#[path = "agent_tests.rs"]
mod agent_tests;

//! Use only shipped read-only examples and per-test scratch directories.
use scidraw_archive::{object, pack, unpack};
use scidraw_storage::{checkpoint, decode, digest, directory, encode, existing, lease, read, save};
use serde_json::{json, Value};
#[cfg(unix)]
use std::os::unix::fs::{symlink, PermissionsExt};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
};
use uuid::Uuid;

const GEOLOGY: &[u8] = include_bytes!("../../../resources/examples/geology.scidraw");

struct Scratch(PathBuf);
impl Scratch {
    fn create() -> Self {
        let dir = std::env::temp_dir().join(format!("scidraw-storage-test-{}", Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
    fn no_staging_files(&self) {
        for item in fs::read_dir(&self.0).unwrap() {
            assert!(!item
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".scidraw-"));
        }
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn bundled_science_project_keeps_editable_data_and_one_embedded_photo() {
    let data = include_bytes!("../../../resources/examples/science.scidraw");
    let doc = decode(data).unwrap();
    assert_eq!(doc["pages"].as_array().unwrap().len(), 4);
    assert_eq!(
        doc["pages"][1]["content"]["edges"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let plot = &doc["pages"][2]["content"]["nodes"][0];
    assert_eq!(plot["type"], "core.chart");
    assert_eq!(plot["params"]["kind"], "heat");
    assert_eq!(plot["params"]["data"][5], json!(["R5", "14", "", "21"]));
    assert_eq!(doc["nodes"][0]["params"]["scale"]["length"], 50);
    let saved = encode(&doc).unwrap();
    let files = unpack(&saved).unwrap();
    assert_eq!(files.keys().filter(|k| k.starts_with("media/")).count(), 1);
    assert_eq!(decode(&saved).unwrap(), doc);
}

#[test]
fn opens_edits_and_saves_all_legacy_projects() {
    let scratch = Scratch::create();
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/examples");
    for name in [
        "branch.scidraw",
        "gallery.scidraw",
        "geology.scidraw",
        "handoff.scidraw",
        "minimal.scidraw",
    ] {
        let old = read(&examples.join(name)).unwrap();
        let mut doc = decode(&old).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(doc["format"], "scidraw");
        assert_eq!(doc["schemaVersion"], 1);
        let path = scratch.path(name);
        assert_eq!(existing(&path).unwrap(), None);
        let first = encode(&doc).unwrap();
        save(&path, &first, None).unwrap();
        assert_eq!(decode(&read(&path).unwrap()).unwrap(), doc);
        assert_eq!(existing(&path).unwrap(), Some(digest(&first)));
        doc["revision"] = (doc["revision"].as_u64().unwrap() + 1).into();
        doc["title"] = format!("回读验证 · {name}").into();
        let second = encode(&doc).unwrap();
        save(&path, &second, Some(&digest(&first))).unwrap();
        let reopened = decode(&read(&path).unwrap()).unwrap();
        assert_eq!(reopened, doc);
        assert_eq!(encode(&reopened).unwrap(), second);
    }
    scratch.no_staging_files();
}

#[test]
fn snapshots_are_portable_with_no_plugins_installed() {
    let doc = decode(GEOLOGY).unwrap();
    let nodes = doc["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0]["snapshot"]["parts"].as_array().unwrap().len(), 4);
    assert_eq!(nodes[1]["snapshot"]["parts"].as_array().unwrap().len(), 25);
    let files = unpack(&encode(&doc).unwrap()).unwrap();
    let body = object(&files["document.json"]).unwrap();
    let resources = object(&files["resources.lock.json"]).unwrap();
    assert_eq!(files.len(), 5);
    for (i, node) in nodes.iter().enumerate() {
        assert!(body["nodes"][i].get("snapshot").is_none());
        let path = body["nodes"][i]["snapshotRef"].as_str().unwrap();
        let snapshot = object(&files[path]).unwrap();
        assert_eq!(snapshot, node["snapshot"]);
        let record = &resources["plugins"][i];
        assert_eq!(record["snapshotRef"], path);
        assert_eq!(record["type"], node["type"]);
        assert!(record.get("ports").is_none() && record.get("parts").is_none());
        for key in ["author", "license", "digest", "rights"] {
            assert_eq!(record[key], snapshot[key]);
        }
    }
    assert_eq!(decode(&pack(&files).unwrap()).unwrap(), doc);
}

#[test]
fn rejects_inconsistent_resources_even_with_fresh_checksums() {
    let original = unpack(GEOLOGY).unwrap();
    let doc = object(&original["document.json"]).unwrap();
    let path = doc["nodes"][0]["snapshotRef"].as_str().unwrap();
    for missing in ["styles.json", "document.json", "resources.lock.json", path] {
        let mut files = original.clone();
        files.remove(missing);
        assert!(decode(&pack(&files).unwrap()).is_err(), "{missing}");
    }
    let mut locks = object(&original["resources.lock.json"]).unwrap();
    locks["plugins"][0]["author"] = "并非原作者".into();
    let mut inline = doc.clone();
    inline["nodes"][0]["snapshot"] = json!({});
    let mut duplicate_ref = doc.clone();
    duplicate_ref["nodes"][1]["snapshotRef"] = path.into();
    for (name, content) in [
        ("document.json", inline),
        ("document.json", duplicate_ref),
        ("document.json", json!({"nodes": [null]})),
        ("styles.json", json!({})),
        ("resources.lock.json", locks),
        ("snapshots/orphan.json", json!({})),
    ] {
        let mut files = original.clone();
        files.insert(name.into(), serde_json::to_vec(&content).unwrap());
        assert!(decode(&pack(&files).unwrap()).is_err(), "{name}");
    }
    let mut files = original;
    files.insert(
        "styles.json".into(),
        br#"{"paper":{},"pap\u0065r":{}}"#.to_vec(),
    );
    assert!(decode(&pack(&files).unwrap()).is_err());
}

#[test]
fn malformed_project_inputs_are_errors() {
    for doc in [
        json!(false),
        json!([]),
        json!({}),
        json!({"nodes":null}),
        json!({"nodes":[false]}),
        json!({"nodes":[{"snapshot":{}}]}),
        json!({"nodes":[{"snapshotRef":"snapshots/missing.json"}]}),
    ] {
        assert!(encode(&doc).is_err(), "{doc}");
    }
}

#[test]
fn checkpoints_replace_complete_snapshots_in_a_private_directory() {
    let scratch = Scratch::create();
    let private = scratch.path("workspace");
    directory(&private).unwrap();
    #[cfg(unix)]
    assert_eq!(
        fs::metadata(&private).unwrap().permissions().mode() & 0o077,
        0
    );
    let path = private.join("Recovery.json");
    let mut doc = decode(GEOLOGY).unwrap();
    for revision in 1..=3 {
        doc["revision"] = revision.into();
        checkpoint(&path, &doc).unwrap();
        let restored: Value = serde_json::from_slice(&read(&path).unwrap()).unwrap();
        assert_eq!(restored, doc);
        assert_eq!(decode(&encode(&restored).unwrap()).unwrap(), doc);
        #[cfg(unix)]
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
    }
    assert_eq!(fs::read_dir(private).unwrap().count(), 1);
    assert!(checkpoint(&scratch.path("missing/Recovery.json"), &doc).is_err());
}

#[test]
fn page_snapshot_capacity_is_shared_and_a_failed_checkpoint_preserves_recovery() {
    let scratch = Scratch::create();
    let path = scratch.path("Recovery.json");
    let mut doc = decode(GEOLOGY).unwrap();
    let mut board = doc["boards"][0].clone();
    board["id"] = "other".into();
    doc["pages"] = json!([
        {"id":doc["boards"][0]["id"],"name":"A"},
        {"id":"other","name":"B","content":{"boards":[board],"nodes":[],"order":[],"edges":[]}}
    ]);
    let template = doc["nodes"][0].clone();
    let append = |doc: &mut Value, index| {
        let key = format!("item-{index}");
        let mut node = template.clone();
        node["boardId"] = "other".into();
        node["id"] = key.clone().into();
        node["snapshotRef"] = format!("snapshots/{key}.json").into();
        let content = &mut doc["pages"][1]["content"];
        content["nodes"].as_array_mut().unwrap().push(node);
        content["order"].as_array_mut().unwrap().push(key.into());
    };
    // The original page already contains two snapshots.
    for index in 0..994 {
        append(&mut doc, index);
    }
    checkpoint(&path, &doc).unwrap();
    let previous = read(&path).unwrap();
    append(&mut doc, 994);
    assert!(checkpoint(&path, &doc).is_err());
    assert_eq!(read(&path).unwrap(), previous);
    let mut doc: Value = serde_json::from_slice(&previous).unwrap();
    doc["pages"][1]["content"]["nodes"][0]["name"] = "x".repeat(8 << 20).into();
    assert!(checkpoint(&path, &doc).is_err());
    assert_eq!(read(&path).unwrap(), previous);
    scratch.no_staging_files();
}

#[test]
fn stale_digest_busy_original_and_creation_race_preserve_the_file() {
    let scratch = Scratch::create();
    let path = scratch.path("work.scidraw");
    let mut doc = decode(GEOLOGY).unwrap();
    doc["title"] = "修订后".into();
    let edited = encode(&doc).unwrap();
    save(&path, GEOLOGY, None).unwrap();
    assert!(save(&path, &edited, None).is_err());
    let expected = digest(GEOLOGY);
    let busy = File::open(&path).unwrap();
    busy.try_lock().unwrap();
    assert!(save(&path, &edited, Some(&expected)).is_err());
    drop(busy);
    assert_eq!(read(&path).unwrap(), GEOLOGY);
    fs::write(&path, &edited).unwrap();
    assert!(save(&path, GEOLOGY, Some(&expected)).is_err());
    assert_eq!(read(&path).unwrap(), edited);
    assert!(save(&scratch.path("missing.scidraw"), GEOLOGY, Some(&expected)).is_err());
    scratch.no_staging_files();
}

#[cfg(unix)]
#[test]
fn symlinks_are_never_followed_and_non_regular_files_are_refused() {
    let scratch = Scratch::create();
    let original = scratch.path("original.scidraw");
    save(&original, GEOLOGY, None).unwrap();
    let alias = scratch.path("alias.scidraw");
    symlink(&original, &alias).unwrap();
    assert!(read(&alias).is_err());
    assert!(existing(&alias).is_err());
    assert!(save(&alias, b"bad", None).is_err());
    assert!(save(&alias, b"bad", Some(&digest(GEOLOGY))).is_err());
    assert!(alias.is_symlink());
    let recovery = scratch.path("Recovery.json");
    symlink(&original, &recovery).unwrap();
    // Atomic rename may replace the link itself. It must never truncate its target.
    let _ = checkpoint(&recovery, &json!({"revision":42}));
    assert_eq!(read(&original).unwrap(), GEOLOGY);
    let alias_dir = scratch.path("alias-dir");
    symlink(&scratch.0, &alias_dir).unwrap();
    assert!(directory(&alias_dir).is_err());
    assert!(read(&scratch.0).is_err());
    let oversized = scratch.path("oversized.scidraw");
    File::create(&oversized)
        .unwrap()
        .set_len((32 << 20) + 1)
        .unwrap();
    assert!(read(&oversized).is_err());
    scratch.no_staging_files();
}

#[cfg(windows)]
#[test]
fn windows_junctions_cannot_redirect_recovery_or_output_grants() {
    use scidraw_storage::OutputDirectory;
    use std::process::Command;

    let scratch = Scratch::create();
    let real = scratch.path("original");
    let link = scratch.path("junction");
    directory(&real.join("图稿")).unwrap();
    // A junction needs no developer mode or symlink privilege. Only literal
    // names inside this test's new directory are passed to PowerShell.
    let status = Command::new("pwsh.exe")
        .current_dir(&scratch.0)
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg("New-Item -ItemType Junction -Path junction -Target (Resolve-Path -LiteralPath original).Path -ErrorAction Stop | Out-Null")
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(link.canonicalize().unwrap(), real.canonicalize().unwrap());
    assert!(directory(&link).is_err());
    assert!(lease(&link).is_err());
    assert!(OutputDirectory::open(&link).is_err());
    assert!(OutputDirectory::open(&link.join("图稿")).is_err());
    assert!(OutputDirectory::open(&real.join("图稿")).is_ok());
    assert!(!real.join(".workspace.lock").exists());
    assert_eq!(fs::read_dir(real.join("图稿")).unwrap().count(), 0);
    fs::remove_dir(link).unwrap();
}

#[cfg(windows)]
#[test]
fn windows_unicode_paths_and_file_limits() {
    let scratch = Scratch::create();
    let root = scratch.path("论文 图件 · α");
    directory(&root).unwrap();
    let path = root.join("图 ①.scidraw");
    save(&path, GEOLOGY, None).unwrap();
    assert_eq!(read(&path).unwrap(), GEOLOGY);
    assert!(save(&path, b"new", None).is_err());
    assert_eq!(read(&path).unwrap(), GEOLOGY);
    assert!(read(&root).is_err());
    let oversized = scratch.path("oversized.scidraw");
    File::create(&oversized)
        .unwrap()
        .set_len((32 << 20) + 1)
        .unwrap();
    assert!(read(&oversized).is_err());
}

#[test]
fn one_recovery_lease_at_a_time() {
    let scratch = Scratch::create();
    let root = scratch.path("lease");
    let first = lease(&root).unwrap();
    assert!(lease(&root).is_err());
    drop(first);
    let _next = lease(&root).unwrap();
}

#[test]
fn compact_incremental_edits_and_never_apply_a_foreign_step() {
    use scidraw_storage::{quarantine_delta, read_recovery, Recovery};
    let scratch = Scratch::create();
    let file = scratch.path("Recovery.json");
    let log = file.with_extension("delta");
    let writer = Recovery::new(file.clone());
    let mut doc = decode(GEOLOGY).unwrap();
    doc["revision"] = 1.into();
    writer.commit(None, &doc).unwrap();
    let first = read(&file).unwrap();
    let mut oldest = None;
    for i in 2..=52 {
        let previous = doc.clone();
        doc["nodes"][0]["name"] = format!("岩层 {i}").into();
        doc["nodes"][0]["frameMm"]["x"] = json!(10.0 + (i % 8) as f64);
        doc["revision"] = i.into();
        if i % 2 == 1 {
            doc["edges"][0]["color"] = "#123456".into();
        } else {
            doc["edges"][0].as_object_mut().unwrap().remove("color");
        }
        writer.commit(Some(&previous), &doc).unwrap();
        if i == 2 {
            let step = read(&log).unwrap();
            assert!(step.len() * 3 < first.len());
            assert_eq!(first, read(&file).unwrap());
            oldest = Some(step);
        }
        assert_eq!(read_recovery(&file).unwrap(), Some(doc.clone()));
    }
    assert_ne!(first, read(&file).unwrap());
    writer.commit(None, &doc).unwrap();
    assert!(!log.exists());
    fs::write(&log, oldest.unwrap()).unwrap();
    assert!(read_recovery(&file).is_err());
    assert!(quarantine_delta(&file).unwrap().unwrap().exists());
    assert_eq!(read_recovery(&file).unwrap(), Some(doc));
    scratch.no_staging_files();
}

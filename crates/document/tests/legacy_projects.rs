//! Published verification files only. Read the original archives as immutable
//! bytes and keep all saves, journals and undo operations in memory.
use scidraw_document::{Engine, Services};
use scidraw_storage::{decode, encode};
use serde_json::{json, Value};

struct Host;
impl Services for Host {
    fn journal(&self, doc: &Value) -> bool {
        // The history checkpoint must remain portable without installed packs.
        encode(doc).is_ok()
    }
    fn check(&self, scene: &Value) -> Value {
        #[cfg(any(target_os = "macos", windows))]
        {
            scidraw_rendering::check(scene)
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            let _ = scene;
            json!([])
        }
    }
}
type Editor = Engine<Host>;
fn ok(e: &mut Editor, mut request: Value) {
    request["revision"] = e.revision().into();
    let reply = e.call(request);
    assert_eq!(reply["status"], "ok", "{reply}");
}
fn open(bytes: &[u8]) -> Editor {
    let mut e = Engine::new(Host);
    ok(&mut e, json!({"action":"init","packs":[]}));
    let original = decode(bytes).unwrap();
    ok(&mut e, json!({"action":"open","doc":original}));
    assert_eq!(doc(&mut e), original);
    e
}
fn doc(e: &mut Editor) -> Value {
    e.call(json!({"action":"doc"}))
}
fn switch(e: &mut Editor, key: &str) {
    let rev = e.revision();
    if e.active_page_id() != key {
        ok(e, json!({"action":"page","kind":"switch","id":key}));
    }
    assert_eq!(e.active_page_id(), key);
    assert_eq!(e.revision(), rev);
}
fn render(e: &mut Editor) -> Value {
    let scene = e.call(json!({"action":"scene"}));
    assert!(!scene["parts"].as_array().unwrap().is_empty());
    scene
}

// The pre-save scene and the independently reopened scene must produce
// identical vector and raster exports in the native renderer on this platform.
#[cfg(any(target_os = "macos", windows))]
fn compare_exports(before: &Value, after: &Value) {
    for format in ["svg", "png"] {
        let a = scidraw_rendering::render(before, format, 300).unwrap();
        let b = scidraw_rendering::render(after, format, 300).unwrap();
        assert!(!a.is_empty() && a == b, "{format} changed after re-opening");
    }
}

fn verify(bytes: &[u8], expected: &[(usize, usize, usize)]) {
    let mut source = open(bytes);
    let initial = doc(&mut source);
    let active_id = source.active_page_id().to_owned();
    let manifest = source.call(json!({"action":"state"}))["pages"].clone();
    let pages = manifest.as_array().unwrap();
    assert_eq!(pages.len(), expected.len());
    let mut scenes = vec![];
    for (page, counts) in pages.iter().zip(expected) {
        switch(&mut source, page["id"].as_str().unwrap());
        let board = doc(&mut source);
        let nodes = board["nodes"].as_array().unwrap();
        let edges = board["edges"].as_array().unwrap();
        let snapshots = nodes.iter().filter(|n| n["snapshot"].is_object()).count();
        assert_eq!((nodes.len(), edges.len(), snapshots), *counts);
        scenes.push(render(&mut source));
    }
    switch(&mut source, &active_id);
    assert_eq!(doc(&mut source), initial);
    let saved = encode(&doc(&mut source)).unwrap();
    drop(source);

    let mut reopened = open(&saved);
    assert_eq!(doc(&mut reopened), initial);
    assert_eq!(reopened.call(json!({"action":"state"}))["pages"], manifest);
    for (page, original) in pages.iter().zip(scenes) {
        let page_id = page["id"].as_str().unwrap();
        switch(&mut reopened, page_id);
        let scene = render(&mut reopened);
        assert_eq!(scene, original);
        #[cfg(any(target_os = "macos", windows))]
        compare_exports(&original, &scene);

        let before = doc(&mut reopened);
        ok(
            &mut reopened,
            json!({"action":"edit","ops":[
                {"op":"node.create","type":"core.shape","bind":"$probe","atMm":[0,0]},
                {"op":"node.resize","id":"$probe","patch":{"w":1,"h":1}}
            ]}),
        );
        assert_ne!(render(&mut reopened), original);
        ok(&mut reopened, json!({"action":"undo"}));
        assert_eq!(reopened.active_page_id(), page_id);
        assert_eq!(render(&mut reopened), original);
        let mut undone = doc(&mut reopened);
        assert_eq!(
            reopened.revision(),
            before["revision"].as_u64().unwrap() + 2
        );
        undone["revision"] = before["revision"].clone();
        assert_eq!(undone, before);
    }
}

// Pin the fixture list and counts so missing files, inactive pages or
// individual embedded snapshots cannot silently disappear from coverage.
macro_rules! legacy {
    ($name:ident,$file:literal,$counts:expr) => {
        #[test]
        fn $name() {
            verify(
                include_bytes!(concat!("../../../docs/verification/", $file)),
                $counts,
            )
        }
    };
}
legacy!(tauri_handoff, "tauri/handoff.scidraw", &[(8, 1, 0)]);
legacy!(
    tauri_snapshots,
    "tauri/paper-template.scidraw",
    &[(2, 1, 2)]
);
legacy!(rust_handoff, "rust/handoff.scidraw", &[(8, 1, 0)]);
legacy!(rust_snapshots, "rust/paper-template.scidraw", &[(2, 1, 2)]);
legacy!(
    v06_artboards,
    "v06/artboards.scidraw",
    &[(3, 0, 0), (8, 1, 0)]
);
legacy!(
    v08_publication,
    "v08/publication.scidraw",
    &[(8, 1, 0), (6, 5, 0)]
);

// Generated by the Windows WebView2 editor from synthetic QA inputs. Keep
// these enabled on macOS as well, including all initially inactive boards.
legacy!(windows_snapshots, "windows/snapshots.scidraw", &[(2, 1, 2)]);
legacy!(
    windows_workspace,
    "windows/workspace.scidraw",
    &[(3, 0, 0), (8, 1, 0)]
);
legacy!(
    windows_publication,
    "windows/publication.scidraw",
    &[(8, 1, 0), (6, 5, 0)]
);
legacy!(
    windows_panels,
    "windows/panels.scidraw",
    &[(8, 1, 0), (2, 0, 0), (12, 1, 0)]
);
legacy!(
    windows_science,
    "windows/science.scidraw",
    &[(8, 1, 0), (3, 2, 0), (1, 0, 0), (1, 0, 0)]
);

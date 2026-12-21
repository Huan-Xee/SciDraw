//! Published fixtures and bundled examples. Read the original archives as immutable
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

#[test]
fn structure_legend_approval_changes_only_position_and_undo_restores_every_layer() {
    let mut e = open(include_bytes!(
        "../../../resources/examples/structure.scidraw"
    ));
    let mut before = doc(&mut e);
    let nodes = before["nodes"].as_array().unwrap();
    let index = nodes
        .iter()
        .position(|n| n["params"]["text"] == "深色格 ＝ 两路共享")
        .unwrap();
    let legend = &nodes[index];
    assert_eq!(legend["type"], "core.text");
    assert_eq!(before["edges"].as_array().unwrap().len(), 5);
    let key = &legend["id"];
    ok(&mut e, json!({"action":"select","ids":[key]}));
    ok(&mut e, json!({"action":"bridge","enabled":true}));
    let context = json!({"action":"remote","tool":"context","client":"test","args":{}});
    assert_eq!(e.call(context.clone())["code"], "PAIRING_REQUIRED");
    ok(
        &mut e,
        json!({"action":"allow","client":"test","mode":"preview"}),
    );
    let ctx = e.call(context);
    let request = json!({"action":"remote","tool":"change","client":"test","args":{
        "apiVersion":1,"documentId":ctx["documentId"],"baseRevision":ctx["revision"],
        "requestId":"move","mode":"preview","scope":ctx["scope"],
        "ops":[{"op":"node.move","id":key,"atMm":[156,4]}]}});
    let pending = e.call(request.clone());
    assert_eq!(pending["status"], "pending", "{pending}");
    assert_eq!(e.call(request), pending);
    assert_eq!(doc(&mut e), before);
    let moved = e.call(json!({"action":"decide","client":"test","requestId":"move","accept":true}));
    assert_eq!(moved["status"], "committed", "{moved}");
    let mut expected = before.clone();
    expected["revision"] = (ctx["revision"].as_u64().unwrap() + 1).into();
    expected["nodes"][index]["frameMm"]["x"] = 156.into();
    expected["nodes"][index]["frameMm"]["y"] = 4.into();
    assert_eq!(doc(&mut e), expected);
    assert_eq!(decode(&encode(&expected).unwrap()).unwrap(), expected);
    ok(&mut e, json!({"action":"undo"}));
    before["revision"] = (ctx["revision"].as_u64().unwrap() + 2).into();
    assert_eq!(doc(&mut e), before);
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

// Drive both renderers with the same saved documents. Independent UI runs
// can create different pixels on import or take slightly different samples.
// The public SVG of one fixed document must not depend on the host platform.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn windows_fixed_svg_exports() {
    use scidraw_archive::digest;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/verification");
    let check = |name: &str, source: &[u8], expected: &str| {
        let scene = render(&mut open(source));
        let svg = scidraw_rendering::render(&scene, "svg", 300).unwrap();
        assert_eq!(
            digest(&svg),
            expected,
            "Active board SVG changed for {name}"
        );
    };
    let fixture = |name: &str| std::fs::read(root.join(format!("{name}.scidraw"))).unwrap();
    for (name, reference) in [
        ("rust/handoff", "rust/handoff"),
        ("tauri/handoff", "tauri/handoff"),
        ("rust/paper-template", "paper-template"),
        ("tauri/paper-template", "paper-template"),
        ("v06/artboards", "v06/artboards"),
        ("v08/publication", "v08/publication"),
        ("v10/composition", "v10/composition"),
        ("windows/snapshots", "paper-template"),
        ("windows/workspace", "v06/artboards"),
        ("windows/publication", "v08/publication"),
        ("windows/panels", "v10/composition"),
    ] {
        let reference = std::fs::read(root.join(format!("{reference}.svg"))).unwrap();
        check(name, &fixture(name), &digest(&reference));
    }
    // No corresponding archived SVG. Pin the 1.6 exports from the Windows
    // fixtures, including the embedded photo and the sampled fill color.
    for (name, expected) in [
        (
            "science",
            "7135a401caba66f5f0577ac3a4f852174497b98cf26329d0273c2602ce051cc4",
        ),
        (
            "design",
            "f3d677e39fa431421398510cec2b0d8b8d3bd93fd754cc603eca944011abcc42",
        ),
    ] {
        let path = format!("windows/{name}");
        check(&path, &fixture(&path), expected);
    }
    // Also open the Mac inputs on Windows. Each input keeps its own sampled
    // color or embedded pixels. Both backends must reproduce its archived SVG.
    let mac: Value = serde_json::from_str(include_str!(
        "../../../docs/verification/build21/outputs.json"
    ))
    .unwrap();
    check(
        "macos/design",
        &fixture("macos/design"),
        mac["design"]["v16"]["svg"].as_str().unwrap(),
    );
    check(
        "macos/science",
        include_bytes!("../../../resources/examples/science.scidraw"),
        mac["figures"]["v16"]["svg"].as_str().unwrap(),
    );
}

// Compare the two scenes on the same platform, including PNG refusal on
// the oversized build 17 board. Do not require byte-identical PDF metadata.
#[cfg(any(target_os = "macos", windows))]
fn compare_exports(before: &Value, after: &Value, oversized: bool) {
    for format in ["svg", "png"] {
        if oversized && format == "png" {
            for scene in [before, after] {
                for ppi in [300, 600] {
                    let err = scidraw_rendering::render(scene, "png", ppi).unwrap_err();
                    assert!(err.contains("PNG"), "{err}");
                }
                let pdf = scidraw_rendering::render(scene, "pdf", 300).unwrap();
                assert!(pdf.starts_with(b"%PDF-"));
            }
            continue;
        }
        let a = scidraw_rendering::render(before, format, 300).unwrap();
        let b = scidraw_rendering::render(after, format, 300).unwrap();
        assert!(!a.is_empty() && a == b, "{format} changed after re-opening");
    }
}

fn verify(bytes: &[u8], expected: &[(usize, usize, usize)], oversized: bool) {
    #[cfg(not(any(target_os = "macos", windows)))]
    let _ = oversized;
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
        compare_exports(&original, &scene, oversized);

        let before = doc(&mut reopened);
        ok(
            &mut reopened,
            json!({"action":"edit","ops":[
                {"op":"node.create","type":"core.shape","bind":"$probe","atMm":[0,0]},
                {"op":"node.resize","id":"$probe","patch":{"w":1,"h":1}}
            ]}),
        );
        let changed = render(&mut reopened);
        assert_ne!(changed, original);
        // Reopen the actual edit as well as the unchanged source. Undo only
        // in the first editor, since the journal is local to each machine.
        let edited = doc(&mut reopened);
        let mut next = open(&encode(&edited).unwrap());
        assert_eq!(next.active_page_id(), page_id);
        assert_eq!(doc(&mut next), edited);
        assert_eq!(render(&mut next), changed);
        drop(next);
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
        legacy!($name, "docs/verification/", $file, $counts);
    };
    ($name:ident,$folder:literal,$file:literal,$counts:expr) => {
        #[test]
        fn $name() {
            verify(
                include_bytes!(concat!("../../../", $folder, $file)),
                $counts,
                false,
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
legacy!(
    v10_composition,
    "v10/composition.scidraw",
    &[(8, 1, 0), (2, 0, 0), (12, 1, 0)]
);

#[test]
fn build17_linked() {
    // 900 × 400 mm exceeds 40 million pixels even at 300 ppi. Require the
    // normal budget refusal while retaining editable and vector output.
    verify(
        include_bytes!("../../../docs/verification/build17/linked.scidraw"),
        &[(300, 285, 0)],
        true,
    );
}

legacy!(
    example_branch,
    "resources/examples/",
    "branch.scidraw",
    &[(5, 5, 0)]
);
legacy!(
    example_gallery,
    "resources/examples/",
    "gallery.scidraw",
    &[(58, 0, 0)]
);
legacy!(
    example_geology,
    "resources/examples/",
    "geology.scidraw",
    &[(2, 1, 2)]
);
legacy!(
    example_handoff,
    "resources/examples/",
    "handoff.scidraw",
    &[(8, 1, 0)]
);
legacy!(
    example_minimal,
    "resources/examples/",
    "minimal.scidraw",
    &[(1, 0, 0)]
);
legacy!(
    example_science,
    "resources/examples/",
    "science.scidraw",
    &[(8, 1, 0), (3, 2, 0), (1, 0, 0), (1, 0, 0)]
);

// Synthetic design QA saved on macOS after integrating the Windows port.
legacy!(
    macos_design,
    "macos/design.scidraw",
    &[(8, 1, 0), (3, 0, 0)]
);

// Generated by the Windows WebView2 editor from synthetic QA inputs. Keep
// these enabled on macOS as well, including all initially inactive boards.
legacy!(windows_snapshots, "windows/snapshots.scidraw", &[(2, 1, 2)]);
legacy!(
    windows_design,
    "windows/design.scidraw",
    &[(8, 1, 0), (3, 0, 0)]
);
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

//! Round-trip the exact pack format used by the local template studio.
use scidraw_archive::{object, pack, unpack};
use scidraw_document::{Engine, Services};
use scidraw_geometry as geometry;
use scidraw_packages::{create_template, inspect};
use serde_json::{json, Value};
use std::collections::HashSet;

const SOURCE: &str = "templates/selection.json";
const GEOLOGY: &[u8] = include_bytes!("../../../resources/examples/geology.scidrawpack");

fn load(data: &[u8]) -> Result<Value, String> {
    inspect(data, |_, _, _| panic!("fragments store no SVG files"))
}

fn board() -> Value {
    let geology = inspect(GEOLOGY, |_, _, _| {
        Ok(json!([{"kind":"rect","x":1,"y":1,"w":16,"h":20,"fill":"#123456"}]))
    })
    .unwrap();
    let catalog = geometry::catalog(&json!([geology])).unwrap();
    let create = |id: &str, ty: &str, x: u32, y: u32| {
        let item = catalog
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["type"] == ty)
            .or_else(|| geometry::get(ty))
            .unwrap();
        geometry::make_node(item, &json!([x, y]), &json!({}), id, "elsewhere").unwrap()
    };
    let mut first = create("input", "core.block", 15, 30);
    first["locks"]["style"] = true.into();
    first["overrides"] = json!({"fill":"#123456","printScale":0.9});
    let mut doc = json!({
        "documentId":"unselected","title":"unselected","revision":42,
        "boards":[{"id":"elsewhere","widthMm":220,"heightMm":150}],
        "nodes":[
            first,create("output","core.block",70,30),
            create("formula","core.math",15,50),create("note","core.text",60,50),
            create("mark","core.lib-diamond",15,70),
            create("plugin","org.example.geology@1.0.0/strata",110,65),
            create("unselected","core.block",140,30)
        ],
        "order":["output","input","unselected","mark","note","plugin","formula"],
        "edges":[
            {"id":"local","from":["input","out"],"to":["output","in"],"locked":false,
             "points":[[45,19],[65,19]],"routing":"manual","color":"#303030","printScale":1.25},
            {"id":"external","from":["output","out"],"to":["unselected","in"],"locked":false,
             "points":[],"routing":"auto"}
        ],
        "groups":[
            {"id":"outer","members":["inside","note","formula"]},
            {"id":"inside","members":["input","output"]},
            {"id":"partial","members":["mark","unselected"]}
        ]
    });
    doc["nodes"][3]["params"]["text"] = "x < 10".into();
    doc["nodes"][6]["name"] = "unselected".into();
    doc
}

fn selected() -> Value {
    json!(["input", "output", "formula", "note", "mark", "plugin", "external"])
}
fn make(doc: &Value) -> Vec<u8> {
    create_template(
        doc,
        &selected(),
        &json!({"name":"测量模型","category":"成图","tags":["图件","demo"]}),
    )
    .unwrap()
}
fn tamper(data: &[u8], path: &str, change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut files = unpack(data).unwrap();
    let bytes = files.get_mut(path).unwrap();
    let mut payload = object(bytes).unwrap();
    change(&mut payload);
    *bytes = serde_json::to_vec(&payload).unwrap();
    pack(&files).unwrap()
}

#[test]
fn local_pack_keeps_only_the_selection_and_preserves_editable_resources() {
    let doc = board();
    let data = make(&doc);
    let files = unpack(&data).unwrap();
    assert_eq!(files.len(), 3);
    let payload = std::str::from_utf8(&files[SOURCE]).unwrap();
    for hidden in ["elsewhere", "external", "unselected", "partial"] {
        assert!(!payload.contains(hidden), "{hidden}");
    }
    let wire = object(&files[SOURCE]).unwrap();
    assert!(wire["nodes"][5].get("snapshot").is_none());
    assert_eq!(
        wire["snapshots"]["snapshots/n6.json"],
        doc["nodes"][5]["snapshot"]
    );
    let pack = load(&data).unwrap();
    assert_eq!(pack["author"], "本机用户");
    assert_eq!(pack["license"], "LicenseRef-SciDraw-Personal");
    assert_eq!(pack["minAppVersion"], "0.8.0");
    assert_eq!(pack["permissions"], json!([]));
    assert_eq!(pack["contributes"][0]["tags"], json!(["图件", "demo"]));
    let d = &pack["contributes"][0]["definition"];
    assert_eq!(d["format"], "scidraw.fragment");
    assert_eq!(d["category"], "成图");
    assert_eq!(d["order"], json!(["n2", "n1", "n5", "n4", "n6", "n3"]));
    assert_eq!(
        d["groups"],
        json!([
            {"id":"g1","members":["n1","n2"]},
            {"id":"g2","members":["g1","n4","n3"]}
        ])
    );
    assert_eq!(d["edges"].as_array().unwrap().len(), 1);
    assert_eq!(d["edges"][0]["points"][0][1].as_f64(), Some(0.));
    assert_eq!(d["edges"][0]["from"], json!(["n1", "out"]));
    assert_eq!(d["edges"][0]["printScale"], 1.25);
    assert_eq!(d["nodes"][0]["frameMm"]["x"].as_f64(), Some(0.));
    assert_eq!(d["nodes"][0]["frameMm"]["y"].as_f64(), Some(11.));
    for i in 0..6 {
        for field in ["type", "params", "name", "locks", "overrides", "snapshot"] {
            assert_eq!(d["nodes"][i][field], doc["nodes"][i][field], "{field}");
        }
    }
}

#[test]
fn cropped_connectors_resolve_plugin_ports_without_unselected_obstacles() {
    let mut doc = board();
    doc["edges"] = json!([{
        "id":"feedback","from":["plugin","out"],"to":["input","in"],
        "locked":false,"points":[],"routing":"auto"
    }]);
    let ids = json!(["plugin", "input"]);
    let spec = json!({"name":"反馈"});
    let packed = create_template(&doc, &ids, &spec).unwrap();
    let pack = load(&packed).unwrap();
    let d = &pack["contributes"][0]["definition"];
    assert_eq!(d["edges"][0]["from"], json!(["n2", "out"]));
    assert_eq!(d["boardMm"][1].as_f64(), Some(63.));
    doc["nodes"][6]["frameMm"] = json!({"x":105,"y":90,"w":36,"h":5});
    assert_eq!(create_template(&doc, &ids, &spec).unwrap(), packed);
}

#[test]
fn vector_and_typeset_math_remain_editable_and_validate_their_contents() {
    let mut doc = board();
    doc["nodes"][2]["params"] = json!({
        "text":"x","tex":{"engine":"MathJax 3.2.2","width":606,"height":520,"baseline":500,
        "paths":[],"labels":[{"text":"x","x":0,"y":500,"size":900}]}
    });
    doc["nodes"][4]["type"] = "core.vector".into();
    doc["nodes"][4]["params"] = json!({
        "d":"M 0 0 L 20 0 Q 20 10 10 10 Z","w":20,"h":10,"sw":0.3,"stroke":true,"fill":false
    });
    let packed = create_template(
        &doc,
        &json!(["formula", "mark"]),
        &json!({"name":"图和公式"}),
    )
    .unwrap();
    let pack = load(&packed).unwrap();
    let nodes = &pack["contributes"][0]["definition"]["nodes"];
    assert_eq!(nodes[0]["params"], doc["nodes"][2]["params"]);
    assert_eq!(nodes[1]["params"], doc["nodes"][4]["params"]);
    let broken = tamper(&packed, SOURCE, |d| {
        d["nodes"][1]["params"]["d"] = "Z".into()
    });
    assert!(load(&broken).is_err());
    let bad_tex = tamper(&packed, SOURCE, |d| {
        d["nodes"][0]["params"]["tex"]["paths"] = json!(["<svg>"])
    });
    assert!(load(&bad_tex).is_err());
}

#[test]
fn ids_are_stable_for_remapping_and_distinct_for_different_content() {
    let mut doc = board();
    let pack = make(&doc);
    assert_eq!(pack, make(&doc));
    for node in doc["nodes"].as_array_mut().unwrap() {
        node["frameMm"]["x"] = (node["frameMm"]["x"].as_u64().unwrap() + 10).into();
    }
    doc["edges"][0]["points"] = json!([[55, 19], [75, 19]]);
    assert_eq!(pack, make(&doc));
    doc["nodes"][3]["params"]["text"] = "edited".into();
    assert_ne!(
        load(&pack).unwrap()["key"],
        load(&make(&doc)).unwrap()["key"]
    );
    let text = create_template(
        &doc,
        &json!(["note"]),
        &json!({
            "name":"单行","author":"A","license":"LicenseRef-SciDraw-Team"
        }),
    )
    .unwrap();
    let pack = load(&text).unwrap();
    assert_eq!(pack["license"], "LicenseRef-SciDraw-Team");
    let d = &pack["contributes"][0]["definition"];
    assert_eq!(d["category"], "我的模板");
    assert_eq!(d["boardMm"][1].as_f64(), Some(7.));
    assert_eq!(d["groups"], json!([]));
}

#[test]
fn invalid_metadata_and_changed_selection_are_rejected() {
    let doc = board();
    for ids in [
        json!([]),
        json!(["local"]),
        json!(["input", "absent"]),
        json!(["note", "note"]),
    ] {
        assert!(create_template(&doc, &ids, &json!({"name":"标题"})).is_err());
    }
    for spec in [
        json!({}),
        json!({"name":" \n"}),
        json!({"name":"A","tags":[""]}),
        json!({"name":"A","license":"unknown"}),
        json!({"name":"A","category":"favorites"}),
        json!({"name":"A","author":"\u{202e}ABC"}),
        json!({"name":"A","script":"bad"}),
    ] {
        assert!(create_template(&doc, &selected(), &spec).is_err());
    }
}

#[test]
fn reject_bad_fragments_even_with_correct_checksums() {
    let data = make(&board());
    for version in ["0.7.0", "1.7.1"] {
        let bad = tamper(&data, "manifest.json", |m| {
            m["minAppVersion"] = version.into()
        });
        assert!(load(&bad).is_err());
    }
    for (path, value) in [
        ("/nodes/0/boardId", json!("b2")),
        ("/nodes/2/type", json!("core.invalid")),
        ("/nodes/0/overrides/fill", json!("url(https://invalid)")),
        ("/nodes/0/frameMm/x", json!(-1)),
        ("/nodes/5/snapshotRef", json!("../doc.json")),
        (
            "/snapshots/snapshots~1n6.json/rights/shareSnapshot",
            json!(false),
        ),
        (
            "/snapshots/snapshots~1n6.json/parts/0/kind",
            json!("script"),
        ),
        ("/snapshots", json!({})),
        ("/order", json!([])),
        ("/edges/0/to/0", json!("missing")),
        ("/groups/1/members/0", json!("g2")),
        ("/groups", json!(null)),
        ("/category", json!("recent")),
        ("/boardMm/0", json!(10)),
    ] {
        let bad = tamper(&data, SOURCE, |d| *d.pointer_mut(path).unwrap() = value);
        assert!(load(&bad).is_err(), "{path}");
    }
    let extra = tamper(&data, SOURCE, |d| d["snapshots"]["unused"] = json!({}));
    assert!(load(&extra).is_err());
    let inline = tamper(&data, SOURCE, |d| d["nodes"][0]["snapshot"] = json!({}));
    assert!(load(&inline).is_err());
}

struct Host;
impl Services for Host {
    fn journal(&self, _: &Value) -> bool {
        true
    }
    fn check(&self, _: &Value) -> Value {
        json!([])
    }
}

#[test]
fn two_insertions_are_independent_and_each_undo_is_atomic() {
    let pack = load(&make(&board())).unwrap();
    let ty = format!("{}/selection", pack["key"].as_str().unwrap());
    let mut editor = Engine::new(Host);
    let ok = |editor: &mut Engine<Host>, mut req: Value| {
        req["revision"] = editor.revision().into();
        let result = editor.call(req);
        assert_eq!(result["status"], "ok", "{result}");
    };
    ok(&mut editor, json!({"action":"init","packs":[pack]}));
    ok(
        &mut editor,
        json!({"action":"new","width":300,"height":180}),
    );
    for x in [5, 140] {
        ok(
            &mut editor,
            json!({"action":"edit","ops":[{"op":"template.insert","type":ty,"atMm":[x,7]}]}),
        );
    }
    let doc = editor.call(json!({"action":"doc"}));
    let mut ids = HashSet::new();
    for key in ["nodes", "edges", "groups"] {
        for item in doc[key].as_array().unwrap() {
            assert!(ids.insert(item["id"].as_str().unwrap()));
        }
    }
    assert_eq!(ids.len(), 18);
    for i in 0..2 {
        let base = i * 6;
        assert_eq!(doc["order"][base], doc["nodes"][base + 1]["id"]);
        assert_eq!(doc["edges"][i]["from"][0], doc["nodes"][base]["id"]);
        assert_eq!(doc["edges"][i]["points"][0][1].as_f64(), Some(7.));
        assert_eq!(
            doc["groups"][i * 2 + 1]["members"][0],
            doc["groups"][i * 2]["id"]
        );
        let node = &doc["nodes"][base + 5];
        assert_eq!(
            node["snapshotRef"],
            format!("snapshots/{}.json", node["id"].as_str().unwrap())
        );
    }
    ok(&mut editor, json!({"action":"plugins","packs":[]}));
    ok(
        &mut editor,
        json!({"action":"edit","ops":[{"op":"node.setText","id":doc["nodes"][3]["id"],"text":"独立副本"}]}),
    );
    let edited = editor.call(json!({"action":"doc"}));
    assert_eq!(edited["nodes"][3]["params"]["text"], "独立副本");
    assert_eq!(edited["nodes"][9]["params"]["text"], "x < 10");
    ok(&mut editor, json!({"action":"undo"}));
    ok(&mut editor, json!({"action":"undo"}));
    let one = editor.call(json!({"action":"doc"}));
    assert_eq!(one["nodes"].as_array().unwrap().len(), 6);
    assert_eq!(one["groups"].as_array().unwrap().len(), 2);
    assert_eq!(one["edges"].as_array().unwrap().len(), 1);
    ok(&mut editor, json!({"action":"undo"}));
    assert_eq!(editor.call(json!({"action":"doc"}))["nodes"], json!([]));
}
#[test]
fn pen_width_round_trip_requires_current_reader() {
    for path in ["/nodes/0/overrides", "/edges/0"] {
        let mut doc = board();
        doc.pointer_mut(path).unwrap()["strokePt"] = json!(1.75);
        let data = make(&doc);
        assert_eq!(load(&data).unwrap()["minAppVersion"], "1.0.0");
        let mislabeled = tamper(&data, "manifest.json", |m| {
            m["minAppVersion"] = "0.8.0".into()
        });
        assert!(load(&mislabeled).is_err());
    }
}

#[test]
fn data_chart_templates_reopen_with_source_and_require_v14() {
    let mut doc = board();
    let chart = geometry::make_node(
        geometry::get("core.chart").unwrap(),
        &json!([10, 10]),
        &json!({"title":"可编辑测量结果"}),
        "measurements",
        "elsewhere",
    )
    .unwrap();
    doc["nodes"] = json!([chart]);
    doc["order"] = json!(["measurements"]);
    doc["edges"] = json!([]);
    doc.as_object_mut().unwrap().remove("groups");
    let data = create_template(&doc, &doc["order"], &json!({"name":"测量结果"})).unwrap();
    let pack = load(&data).unwrap();
    assert_eq!(pack["minAppVersion"], "1.4.0");
    assert!(pack.to_string().contains("可编辑测量结果"));
    let old = tamper(&data, "manifest.json", |m| {
        m["minAppVersion"] = "1.3.0".into()
    });
    assert!(load(&old).is_err());
    doc["nodes"][0]["type"] = "core.photo".into();
    assert!(create_template(&doc, &doc["order"], &json!({"name":"照片"})).is_err());
}

#[test]
fn localized_strip_templates_round_trip_and_require_v15_only_when_needed() {
    let mut doc = board();
    let catalog = geometry::catalog(&json!([])).unwrap();
    let strip = geometry::make_node(
        catalog
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["type"] == "core.strip")
            .unwrap(),
        &json!([12, 20]),
        &json!({"count":20,"highlight":8}),
        "samples",
        "elsewhere",
    )
    .unwrap();
    doc["nodes"] = json!([strip]);
    doc["order"] = json!(["samples"]);
    doc["edges"] = json!([]);
    doc.as_object_mut().unwrap().remove("groups");
    let create =
        |doc: &Value| create_template(doc, &doc["order"], &json!({"name":"Strip"})).unwrap();
    assert_eq!(load(&create(&doc)).unwrap()["minAppVersion"], "0.8.0");
    doc["nodes"][0]["params"]["labelLocale"] = json!("fr");
    let data = create(&doc);
    assert_eq!(load(&data).unwrap()["minAppVersion"], "1.5.0");
    let wire = object(&unpack(&data).unwrap()[SOURCE]).unwrap();
    assert_eq!(wire["nodes"][0]["params"]["labelLocale"], "fr");
    let mislabeled = tamper(&data, "manifest.json", |manifest| {
        manifest["minAppVersion"] = "1.4.0".into()
    });
    assert!(load(&mislabeled).is_err());
}

#[test]
fn styled_template_preserves_geometry_and_rejects_a_downgraded_manifest() {
    let mut doc = board();
    let node = &mut doc["nodes"][0];
    node["lockAspect"] = false.into();
    let data = make(&doc);
    assert_eq!(load(&data).unwrap()["minAppVersion"], "1.6.0");
    let node = &mut doc["nodes"][0];
    node["rotationDeg"] = (-60).into();
    node["flipY"] = true.into();
    node["skewDeg"] = 27.into();
    node["overrides"]["radiusMm"] = 3.into();
    node["overrides"]["gradient"] = json!({"end":"#441177", "angle":-90});
    node["overrides"]["shadow"] = json!({"x":-2, "y":5,"color":"#123456","opacity":0.5});
    node["overrides"]["opacity"] = 0.8.into();
    let data = make(&doc);
    let pack = load(&data).unwrap();
    assert_eq!(pack["minAppVersion"], "1.6.0");
    let wire = object(&unpack(&data).unwrap()[SOURCE]).unwrap();
    let entry = &wire["nodes"][0];
    for k in ["overrides", "skewDeg", "rotationDeg", "flipY", "lockAspect"] {
        assert_eq!(entry[k], doc["nodes"][0][k]);
    }
    let [x, y, w, h] = geometry::transform::visual_frame(entry);
    assert!(
        x >= 1.999
            && y >= -0.001
            && x + w <= wire["boardMm"][0].as_f64().unwrap() + 0.001
            && y + h + 5. <= wire["boardMm"][1].as_f64().unwrap() + 0.001
    );
    let mislabeled = tamper(&data, "manifest.json", |m| {
        m["minAppVersion"] = "1.5.0".into()
    });
    assert!(load(&mislabeled).unwrap_err().contains("1.6.0"));
}

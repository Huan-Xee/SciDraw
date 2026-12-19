//! The TeX input renderer is only needed at edit time. These fixtures
//! exercise the native document, rendering, history and archive paths.
use scidraw_document::{Engine, Services};
use scidraw_geometry::invoke;
use scidraw_storage::{decode, encode};
use serde_json::{json, Value};

struct Host;
impl Services for Host {
    fn journal(&self, _: &Value) -> bool {
        true
    }
    fn check(&self, _: &Value) -> Value {
        json!([])
    }
}
type Editor = Engine<Host>;

fn doc(e: &mut Editor) -> Value {
    e.call(json!({"action":"doc"}))
}
fn ok(e: &mut Editor, mut request: Value) {
    request["revision"] = e.revision().into();
    let reply = e.call(request);
    assert_eq!(reply["status"], "ok", "{reply}");
}

fn sample() -> Value {
    invoke("tex.prepare",json!([r"\frac{\alpha_1}{\text{温}}", [0,-800,1300,1200], [
        {"kind":"path","transforms":["scale(1,-1)","translate(20 40) scale(0.5)"],
        "d":"M0 0H120V200Q230 330 370 200T600 0Z"},
        {"kind":"rect","x":20,"y":0,"w":1240,"h":60,"stroke":0,"transforms":["scale(1,-1)"]},
        {"kind":"text","text":"温","x":350,"y":300,"size":500,"transforms":["scale(1,-1)","scale(1,-1)"]}
    ]])).unwrap()
}
fn with_equation() -> Editor {
    let mut e = Engine::new(Host);
    ok(&mut e, json!({"action":"init"}));
    ok(&mut e, json!({"action":"new"}));
    let mut plan = invoke(
        "tex.operations",
        json!([sample(),null,{"board":doc(&mut e)["boards"][0],"size":12}]),
    )
    .unwrap();
    plan["ops"][0]["atMm"] = json!([10, 10]);
    ok(&mut e, json!({"action":"edit","ops":plan["ops"]}));
    e
}

#[test]
fn equation_survives_archive_and_edit_as_one_undoable_transaction() {
    let mut e = with_equation();
    let before = doc(&mut e);
    let node = &before["nodes"][0];
    let params = sample();
    assert_eq!(node["params"], params);
    assert_eq!(node["overrides"]["size"].as_f64(), Some(12.));
    assert_eq!(
        params["tex"]["paths"][0],
        "M20 760L80 760L80 660Q135 595 205 660Q275 725 320 760Z"
    );
    let scene = e.call(json!({"action":"scene"}));
    assert_eq!(scene["parts"][0]["kind"], "path");
    assert_eq!(scene["parts"][2]["text"], "温");
    ok(&mut e, json!({"action":"undo"}));
    assert_eq!(doc(&mut e)["nodes"], json!([]));
    ok(&mut e, json!({"action":"redo"}));
    assert_eq!(doc(&mut e)["nodes"], before["nodes"]);
    let reopened = decode(&encode(&before).unwrap()).unwrap();
    ok(&mut e, json!({"action":"open","doc":reopened}));
    assert_eq!(e.call(json!({"action":"scene"}))["parts"], scene["parts"]);
    let changed = invoke(
        "tex.prepare",
        json!([r"\boxed{x}", [0,-800,900,1000],[
            {"kind":"rect","transforms":[],"x":50,"y":-750,"w":800,"h":900,"stroke":60}
        ]]),
    )
    .unwrap();
    let plan = invoke(
        "tex.operations",
        json!([changed,node,{"board":before["boards"][0],"size":10}]),
    )
    .unwrap();
    ok(&mut e, json!({"action":"edit","ops":plan["ops"]}));
    let after = doc(&mut e);
    assert_eq!(after["nodes"][0]["params"], changed);
    assert_ne!(after["nodes"][0]["frameMm"], node["frameMm"]);
    ok(&mut e, json!({"action":"undo"}));
    assert_eq!(doc(&mut e)["nodes"], before["nodes"]);
}

#[test]
fn legacy_text_changes_invalidate_geometry_but_errors_keep_the_original() {
    let mut e = with_equation();
    let before = doc(&mut e);
    let node = &before["nodes"][0];
    let id = &node["id"];
    let mut bad = sample();
    bad["tex"]["paths"][0] = json!("M0 0L1 1Z\"/><script>");
    for op in [
        json!({"op":"node.setText","id":id,"text":r"\unknown{a}"}),
        json!({"op":"node.setParams","id":id,"patch":bad}),
        json!({"op":"node.setParams","id":id,"patch":{"tex":sample()["tex"]}}),
    ] {
        let reply = e.call(json!({"action":"edit","revision":e.revision(),"ops":[op]}));
        assert_ne!(reply["status"], "ok", "{reply}");
        assert_eq!(doc(&mut e), before);
    }
    for op in [
        json!({"op":"node.setText","id":id,"text":"x^2"}),
        json!({"op":"node.setParams","id":id,"patch":{"text":"x^2"}}),
    ] {
        ok(&mut e, json!({"action":"edit","ops":[op]}));
        assert_eq!(doc(&mut e)["nodes"][0]["params"], json!({"text":"x^2"}));
        ok(&mut e, json!({"action":"undo"}));
        assert_eq!(doc(&mut e)["nodes"], before["nodes"]);
    }
    let board = &before["boards"][0];
    for lock in ["params", "position", "style"] {
        let mut locked = node.clone();
        locked["locks"][lock] = json!(true);
        assert!(invoke(
            "tex.operations",
            json!([sample(),locked,{"board":board,"size":30}])
        )
        .is_err());
    }
}

#[test]
fn reopening_a_scaled_equation_keeps_its_frame_and_allows_actual_point_size_edits() {
    let mut e = with_equation();
    ok(
        &mut e,
        json!({"action":"edit","ops":[
            {"op":"board.publication","profile":"single-85","mode":"scale","widthMm":85}
        ]}),
    );
    let saved = doc(&mut e);
    let before = e.call(json!({"action":"scene"}));
    let restored = decode(&encode(&saved).unwrap()).unwrap();
    ok(&mut e, json!({"action":"open","doc":restored}));
    assert_eq!(before, e.call(json!({"action":"scene"})));
    let node = &saved["nodes"][0];
    let board = &saved["boards"][0];
    let size = &node["overrides"]["size"];
    assert_eq!(size, &json!(6.538));
    let unchanged = invoke(
        "tex.operations",
        json!([sample(),node,{"board":board,"size":size}]),
    )
    .unwrap();
    assert_eq!(unchanged["ops"], json!([]));
    let changed = invoke(
        "tex.operations",
        json!([sample(),node,{"board":board,"size":8.5}]),
    )
    .unwrap();
    ok(&mut e, json!({"action":"edit","ops":changed["ops"]}));
    let edited = doc(&mut e);
    let n = &edited["nodes"][0];
    assert_eq!(n["overrides"]["size"], 8.5);
    let parts = scidraw_geometry::node_parts(n).unwrap();
    let mut full_size = n.clone();
    full_size["overrides"]
        .as_object_mut()
        .unwrap()
        .remove("printScale");
    assert_eq!(parts, scidraw_geometry::node_parts(&full_size).unwrap());
    let label_mm = parts[2]["size"].as_f64().unwrap();
    assert!((label_mm - 8.5 * scidraw_geometry::PT * 0.5).abs() < 1e-9);
}

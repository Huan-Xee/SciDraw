//! Durable local editing of shape geometry and appearance.
use scidraw_document::{Engine, Services};
use scidraw_geometry as g;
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
fn ok(e: &mut Editor, mut msg: Value) {
    msg["revision"] = e.revision().into();
    let response = e.call(msg);
    assert_eq!(response["status"], "ok", "{response}");
}
fn document(e: &mut Editor) -> Value {
    e.call(json!({"action":"doc"}))
}
fn apply(e: &mut Editor, op: Value) {
    ok(e, json!({"action":"edit","ops":[op]}));
}
fn refused(e: &mut Editor, op: Value, code: &str) {
    let before = document(e);
    let result = e.call(json!({"action":"edit","revision":e.revision(),"ops":[op]}));
    assert_eq!(result["code"], code, "{result}");
    assert_eq!(document(e), before);
}

fn setup() -> (Editor, Value) {
    let mut e = Engine::new(Host);
    ok(&mut e, json!({"action":"init"}));
    ok(&mut e, json!({"action":"new","width":210,"height":150}));
    ok(
        &mut e,
        json!({"action":"edit","ops":[
             {"op":"node.create","bind":"$square","type":"core.lib-square","atMm":[15,25]},
             {"op":"node.create","bind":"$rect","type":"core.shape","atMm":[70,20]},
             {"op":"node.create","type":"core.lib-circle","atMm":[120,25]},
             {"op":"node.create","type":"core.ellipse","atMm":[155,25]},
             {"op":"edge.connect","from":["$square","out"],"to":["$rect","in"]}
        ]}),
    );
    let ids = document(&mut e)["order"].take();
    (e, ids)
}

#[test]
fn decorated_outline_keeps_its_geometry_and_links_through_vertex_edit_history_and_storage() {
    let (mut e, k) = setup();
    let ops = json!([
       {"op":"node.transform","id":k[0],"patch":{"rotationDeg":27,"flipX":true,"skewDeg":-12,"lockAspect":false}},
       {"op":"style.brush","ids":[k[0]],"style":{"gradient":{"end":"#00CCFF","angle":175},"radiusMm":2.5,"opacity":0.55,"shadow":{"x":-3,"y":2,"opacity":0.3,"color":"#1A1A1A"}}}
    ]);
    let before = document(&mut e);
    let draft = e.call(json!({"action":"draft","ops":ops}));
    assert_eq!(document(&mut e), before);
    ok(&mut e, json!({"action":"edit","ops":ops}));
    let styled = document(&mut e);
    assert_eq!(draft["revision"], before["revision"]);
    assert_eq!(
        styled["revision"].as_u64(),
        Some(before["revision"].as_u64().unwrap() + 1)
    );
    assert_eq!(draft["nodes"], styled["nodes"]);
    assert_eq!(draft["edges"], styled["edges"]);
    let square = &styled["nodes"][0];
    assert!(!g::transform::constrained(square));
    let handles = g::vertices::handles(square).unwrap();
    assert_eq!(handles.as_array().unwrap().len(), 8);
    let left = g::endpoint(square, "out", "out").unwrap();
    apply(
        &mut e,
        json!({"op":"node.vertex","id":k[0],"action":"insert","index":1}),
    );
    let converted = document(&mut e);
    let vector = &converted["nodes"][0];
    assert_eq!(vector["type"], "core.vector");
    assert_eq!(vector["lockAspect"], false);
    assert_eq!(vector["id"], k[0]);
    assert_eq!(converted["edges"], before["edges"]);
    assert!(vector["params"]["d"].as_str().unwrap().contains('C'));
    assert_eq!(
        g::vertices::handles(vector)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        9
    );
    assert_eq!(
        vector["overrides"]["gradient"],
        square["overrides"]["gradient"]
    );
    assert!(vector["overrides"].get("radiusMm").is_none());
    assert_eq!(
        left,
        g::endpoint(
            &decode(&encode(&styled).unwrap()).unwrap()["nodes"][0],
            "out",
            "out"
        )
        .unwrap()
    );
    ok(&mut e, json!({"action":"undo"}));
    assert_eq!(document(&mut e)["nodes"], styled["nodes"]);
    ok(&mut e, json!({"action":"redo"}));
    let saved = decode(&encode(&document(&mut e)).unwrap()).unwrap();
    ok(&mut e, json!({"action":"open","doc":saved}));
    assert_eq!(document(&mut e)["nodes"], converted["nodes"]);
    assert_eq!(
        e.call(json!({"action":"scene"})),
        g::scene(&converted).unwrap()
    );
    assert!(!e.can_repeat());
}

#[test]
fn invalid_design_parameters_and_locked_nodes_never_partially_commit() {
    let (mut e, k) = setup();
    for patch in [
        json!({"skewDeg":66}),
        json!({"rotationDeg":400}),
        json!({"flipX":1}),
        json!({"lockAspect":"true"}),
        json!({"width":4}),
        json!({"skewDeg":null}),
    ] {
        refused(
            &mut e,
            json!({"op":"node.transform","id":k[1],"patch":patch}),
            "INVALID_INPUT",
        );
    }
    for style in [
        json!({"opacity":10}),
        json!({"radiusMm":-1}),
        json!({"gradient":{"end":"url(a)","angle":20}}),
        json!({"shadow":{"x":1,"y":2,"color":"#110011","opacity":2}}),
        json!({"gradient":{"end":"#CCDDEE","angle":0,"image":"example"}}),
    ] {
        refused(
            &mut e,
            json!({"op":"style.brush","ids":[k[0],k[1]],"style":style}),
            "INVALID_INPUT",
        );
    }
    apply(
        &mut e,
        json!({"op":"lock.patch","id":k[0],"patch":{"position":true,"style":true}}),
    );
    for op in [
        json!({"op":"node.transform","id":k[0],"patch":{"rotationDeg":45}}),
        json!({"op":"node.vertex","id":k[0],"action":"move","index":0,"delta":[1,1]}),
        json!({"op":"order.selection","ids":[k[0],k[1]],"kind":"front"}),
        json!({"op":"style.brush","ids":[k[0]],"style":{"opacity":0.5}}),
    ] {
        refused(&mut e, op, "OBJECT_LOCKED");
    }
    let old = document(&mut e);
    let r = e.call(json!({"action":"edit","revision":e.revision(),"ops":[
        {"op":"node.transform","id":k[1],"patch":{"flipY":true}},
        {"op":"node.transform","id":k[0],"patch":{"flipY":true}}
    ]}));
    assert_eq!(r["code"], "OBJECT_LOCKED");
    assert_eq!(old, document(&mut e));
}

#[test]
fn repeat_uses_new_targets_and_preserves_ratios_order_and_undo() {
    let (mut e, k) = setup();
    let repeat = json!({"op":"editor.repeat"});
    apply(
        &mut e,
        json!({"op":"node.transform","id":k[1],"patch":{"rotationDeg":35,"flipX":true}}),
    );
    ok(&mut e, json!({"action":"select","ids":[k[2]]}));
    refused(
        &mut e,
        json!({"op":"node.transform","id":k[1],"patch":{"skewDeg":99}}),
        "INVALID_INPUT",
    );
    for (angle, flip) in [(35, true), (70, false)] {
        apply(&mut e, repeat.clone());
        let d = document(&mut e);
        assert_eq!(d["nodes"][2]["rotationDeg"], angle);
        assert_eq!(d["nodes"][2]["flipX"], flip);
        assert_eq!(d["nodes"][1]["rotationDeg"], 35);
    }
    apply(
        &mut e,
        json!({"op":"node.resize","id":k[1],"patch":{"w":21,"h":15}}),
    );
    apply(&mut e, repeat.clone());
    let d = document(&mut e);
    assert_eq!(d["nodes"][2]["frameMm"]["w"], 21);
    assert_eq!(d["nodes"][2]["frameMm"]["h"], 21);
    apply(
        &mut e,
        json!({"op":"order.selection","ids":[k[0],k[2]],"kind":"raise"}),
    );
    assert_eq!(document(&mut e)["order"], json!([k[1], k[0], k[3], k[2]]));
    ok(&mut e, json!({"action":"undo"}));
    assert_eq!(document(&mut e)["order"], k);
    ok(&mut e, json!({"action":"redo"}));
    apply(
        &mut e,
        json!({"op":"order.selection","ids":[k[0],k[2]],"kind":"back"}),
    );
    assert_eq!(document(&mut e)["order"], json!([k[0], k[2], k[1], k[3]]));
    ok(&mut e, json!({"action":"new","width":160,"height":80}));
    assert!(!e.can_repeat());
    refused(&mut e, repeat, "INVALID_INPUT");
}

//! Native edit scenarios and reference scenes captured from the original
//! G.scene implementation for the five distributed .scidraw archives.
//! The gallery reference includes its updated SciDraw heading.
use scidraw_document::{Engine, Services};
use scidraw_storage::{decode, digest, encode};
use serde_json::{json, Value};
use std::fs;

struct Host;
impl Services for Host {
    fn journal(&self, _: &Value) -> bool {
        true
    }
    fn check(&self, _: &Value) -> Value {
        json!([])
    }
}

fn editor() -> Engine<Host> {
    let mut engine = Engine::new(Host);
    for action in ["init", "new"] {
        let reply = engine.call(json!({"action":action}));
        assert_eq!(reply["status"], "ok", "{reply}");
    }
    engine
}

// Canonicalize object order and integer/floating spellings while retaining
// part order, text, colors, paths and every position in the reference scenes.
fn normalize(value: &mut Value) {
    match value {
        Value::Object(o) => {
            o.sort_keys();
            o.values_mut().for_each(normalize)
        }
        Value::Array(a) => a.iter_mut().for_each(normalize),
        Value::Number(n) => *value = json!(n.as_f64().unwrap()),
        _ => {}
    }
}
#[test]
fn bundled_projects_match_reference_scenes() {
    let mut engine = editor();
    for (name, count, reference) in [
        (
            "minimal",
            51,
            "ae1f376f22ca0d648657b4b19c50fc2e050dd67120ea3efeae2b91fff68e0cef",
        ),
        (
            "branch",
            20,
            "4c5e1962cce51616ffa206392ad664b68e525327b640a76b1dd197304025d77c",
        ),
        (
            "gallery",
            398,
            "016c5b6d13699977e54999f26f85dc473e3e0cd9cc61befdc359961459fa6f19",
        ),
        (
            "geology",
            31,
            "0562d829ba224681947fd0b923cf0fad03c0b7cf6e0767e467a2258c83990c51",
        ),
        (
            "handoff",
            68,
            "d61ef9d89e2b2ba9a40da59e901adfd9520565279d925f79370023f6104924b6",
        ),
    ] {
        let bytes = fs::read(format!("../../resources/examples/{name}.scidraw")).unwrap();
        let doc = decode(&bytes).unwrap();
        let reply = engine.call(json!({"action":"open","doc":doc}));
        assert_eq!(reply["status"], "ok", "{name}: {reply}");
        let mut scene = engine.call(json!({"action":"scene"}));
        normalize(&mut scene);
        assert_eq!(scene["parts"].as_array().unwrap().len(), count, "{name}");
        assert_eq!(digest(scene.to_string().as_bytes()), reference, "{name}");
    }
}

#[test]
fn legacy_archives_and_journals_keep_content_when_saved_in_current_format() {
    let mut engine = editor();
    let mut old = decode(include_bytes!(
        "../../../resources/examples/geology.scidraw"
    ))
    .unwrap();
    old["format"] = "sfig".into();
    old["title"] = "sfig · 原始实验记录".into();
    let mut expected = old.clone();
    expected["format"] = "scidraw".into();
    for input in [old.clone(), decode(&encode(&old).unwrap()).unwrap()] {
        let result = engine.call(json!({"action":"open", "doc": input}));
        assert_eq!(result["status"], "ok", "{result}");
        let current = engine.call(json!({"action":"doc"}));
        assert_eq!(current, expected);
        assert_eq!(decode(&encode(&current).unwrap()).unwrap(), expected);
    }
    for (format, version) in [("sfig", 2), ("other", 1)] {
        old["format"] = format.into();
        old["schemaVersion"] = version.into();
        let result = engine.call(json!({"action":"open", "doc":old}));
        assert_eq!(result["status"], "rejected");
        assert_eq!(engine.call(json!({"action":"doc"})), expected);
    }
}

fn chain() -> Vec<Value> {
    vec![
        json!({"op":"node.create","type":"core.shape","bind":"$a"}),
        json!({"op":"node.create","type":"core.shape","bind":"$b"}),
        json!({"op":"edge.connect","from":["$a","out"],"to":["$b","in"],"bind":"$link"}),
        json!({"op":"layout.reflow","targetIds":["$b","$a"],"direction":"right","preserveManual":true}),
    ]
}

#[test]
fn dependency_order_overrides_input_order_and_preserves_bends() {
    let mut editor = editor();
    let mut ops = chain();
    ops.insert(
        3,
        json!({"op":"edge.setWaypoints","id":"$link","points":[[74.0005,47],[74,52]]}),
    );
    let reply = editor.call(json!({"action":"edit","revision":0,"ops":ops}));
    assert_eq!(reply["status"], "ok", "{reply}");
    let doc = editor.call(json!({"action":"doc"}));
    assert_eq!(
        doc["nodes"][0]["frameMm"],
        json!({"x":27,"y":41,"w":24,"h":14})
    );
    assert_eq!(
        doc["nodes"][1]["frameMm"],
        json!({"x":105,"y":41,"w":24,"h":14})
    );
    let edge = &doc["edges"][0];
    assert_eq!(edge["from"][0], doc["nodes"][0]["id"]);
    assert_eq!(edge["to"][0], doc["nodes"][1]["id"]);
    assert_eq!(edge["routing"], "manual");
    assert_eq!(edge["points"], json!([[74.001, 47], [74, 52]]));
    editor.call(json!({"action":"undo"}));
    assert_eq!(editor.call(json!({"action":"doc"}))["nodes"], json!([]));
    editor.call(json!({"action":"redo"}));
    assert_eq!(editor.call(json!({"action":"doc"}))["edges"][0], *edge);
}

#[test]
fn invalid_graph_constraints_and_locked_deletes_roll_back_all_operations() {
    let mut editor = editor();
    let original = editor.call(json!({"action":"doc"}));
    let mut cycle = chain();
    cycle.insert(
        3,
        json!({"op":"edge.connect","from":["$b","out"],"to":["$a","in"]}),
    );
    let mut locked = chain();
    locked.push(json!({"op":"lock.patch","id":"$link","patch":{"position":true}}));
    locked.push(json!({"op":"object.delete","id":"$a"}));
    let mut duplicate = chain();
    duplicate[1]["bind"] = json!("$a");
    let mut conflict = chain();
    conflict[3]["sameColumn"] = json!([["$a", "$b"]]);
    for (ops, code, index) in [
        (cycle, "LAYOUT_BLOCKED", 4),
        (locked, "OBJECT_LOCKED", 5),
        (duplicate, "INVALID_INPUT", 1),
        (conflict, "LAYOUT_BLOCKED", 3),
    ] {
        let error = editor.call(json!({"action":"edit","revision":0,"ops":ops}));
        assert_eq!(error["committed"], false, "{error}");
        assert_eq!(error["code"], code, "{error}");
        assert_eq!(error["opIndex"], index, "{error}");
        assert_eq!(editor.call(json!({"action":"doc"})), original);
    }
}

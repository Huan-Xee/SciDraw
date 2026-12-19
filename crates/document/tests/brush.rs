//! A style stamp is a single document edit, including mixed objects.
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
fn sample(e: &mut Editor, key: &Value) -> Value {
    e.call(json!({"action":"styleSample","id":key}))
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
fn stamp(ids: Value, style: Value) -> Value {
    json!({"op":"style.brush","ids":ids,"style":style})
}
fn board() -> Editor {
    let mut e = Engine::new(Host);
    ok(&mut e, json!({"action":"init"}));
    ok(&mut e, json!({"action":"new","width":170,"height":140}));
    ok(
        &mut e,
        json!({"action":"edit","ops":[
            {"op":"node.create","type":"core.block","bind":"$src","atMm":[5,10]},
            {"op":"node.create","type":"core.shape","bind":"$dst","atMm":[60,18]},
            {"op":"node.create","type":"core.text","atMm":[5,40]},
            {"op":"node.create","type":"core.vector","atMm":[55,40]},
            {"op":"node.create","type":"core.vector","atMm":[100,40],"params":{"stroke":false,"sw":0}},
            {"op":"node.create","type":"core.math","atMm":[5,55]},
            {"op":"node.create","type":"core.lib-diamond","atMm":[60,55],"params":{"title":"Test"}},
            {"op":"node.create","type":"core.matrix","atMm":[100,55]},
            {"op":"node.create","type":"core.operator","atMm":[140,55]},
            {"op":"node.create","type":"core.strip","atMm":[10,92]},
            {"op":"edge.connect","from":["$src","out"],"to":["$dst","in"],"bind":"$line"},
            {"op":"edge.setWaypoints","id":"$line","points":[[42,16],[42,25]]}
        ]}),
    );
    e
}
fn close(value: &Value, want: f64) {
    assert!(
        (value.as_f64().unwrap() - want).abs() < 1e-9,
        "{value} vs {want}"
    );
}

#[test]
fn sample_reads_physical_defaults_without_editing() {
    let mut e = board();
    let original = document(&mut e);
    let ids = &original["order"];
    let block = sample(&mut e, &ids[0]);
    close(&block["strokePt"], 0.30 / g::PT);
    assert_eq!(block["size"], 8);
    assert_eq!(block["weight"], 500);
    assert_eq!(block["accent"], g::BLUE);
    assert_eq!(block["ink"], g::INK);
    assert_eq!(block["fill"], "#E6EFFB");
    assert_eq!(
        sample(&mut e, &ids[2]),
        json!({"ink":g::INK,"size":8,"weight":400})
    );
    assert_eq!(sample(&mut e, &ids[4]), json!({"fill":g::PALE}));
    assert_eq!(sample(&mut e, &ids[5]), json!({"ink":g::INK,"size":8}));
    close(&sample(&mut e, &ids[6])["strokePt"], 0.36 / g::PT);
    let line = sample(&mut e, &original["edges"][0]["id"]);
    close(&line["strokePt"], 0.36 / g::PT);
    assert_eq!(line["accent"], g::INK);
    assert_eq!(sample(&mut e, &json!("missing"))["code"], "NOT_FOUND");
    assert_eq!(document(&mut e), original);
}

#[test]
fn preview_commit_history_and_reopen_preserve_the_same_mixed_styles() {
    let mut e = board();
    let style = json!({"ink":"#123456","accent":"#602299","fill":"#FFDDCC","size":12,"weight":700,"strokePt":1.5});
    let mut ids = document(&mut e)["order"].as_array().unwrap().clone();
    apply(
        &mut e,
        json!({"op":"style.patch","id":ids[0],"patch":style}),
    );
    let src = sample(&mut e, &ids[0]);
    assert_eq!(src, style);
    let before = document(&mut e);
    let edge = &before["edges"][0]["id"];
    ids.push(edge.clone());
    let op = stamp(json!(&ids[1..]), src);
    let preview = e.call(json!({"action":"draft","ops":[op]}));
    assert_eq!(document(&mut e), before);
    let scene = g::scene(&preview).unwrap();
    apply(&mut e, op);
    let edited = document(&mut e);
    assert_eq!(edited["nodes"], preview["nodes"]);
    assert_eq!(e.call(json!({"action":"scene"})), scene);
    assert_eq!(
        sample(&mut e, edge),
        json!({"accent":"#602299","strokePt":1.5})
    );
    assert_eq!(edited["edges"][0]["points"], before["edges"][0]["points"]);
    for (i, node) in edited["nodes"].as_array().unwrap().iter().enumerate() {
        for key in ["frameMm", "params", "locks", "name"] {
            assert_eq!(node[key], before["nodes"][i][key]);
        }
        let parts = g::node_parts(node).unwrap();
        let items = parts.as_array().unwrap();
        if [0, 1, 3, 6, 7, 8, 9].contains(&i) {
            let major = items
                .iter()
                .filter_map(|p| p["sw"].as_f64())
                .fold(0., f64::max);
            close(&json!(major), 1.5 * g::PT);
            assert!(items.iter().any(|p| p["stroke"] == style["accent"]));
            assert!(items.iter().any(|p| p["fill"] == style["fill"]));
        }
        if [0, 2, 6, 8, 9].contains(&i) {
            let text = items
                .iter()
                .find(|p| p["kind"] == "text" && p["fill"] == style["ink"])
                .unwrap();
            close(&text["size"], 12. * g::PT);
            assert_eq!(text["weight"], 700);
        }
    }
    let matrix = g::node_parts(&edited["nodes"][7]).unwrap();
    close(&matrix[3]["sw"], 1.5 * g::PT * 0.17 / 0.32);
    assert_eq!(edited["nodes"][4]["overrides"], json!({"fill":"#FFDDCC"}));
    assert_eq!(
        edited["nodes"][5]["overrides"],
        json!({"size":12,"ink":"#123456"})
    );
    assert_eq!(scene["parts"][0]["stroke"], "#602299");
    assert_eq!(scene["parts"][1]["fill"], "#602299");
    close(&scene["parts"][0]["sw"], 1.5 * g::PT);
    ok(&mut e, json!({"action":"undo"}));
    assert_eq!(document(&mut e)["nodes"], before["nodes"]);
    assert_eq!(document(&mut e)["edges"], before["edges"]);
    ok(&mut e, json!({"action":"redo"}));
    assert_eq!(e.call(json!({"action":"scene"})), scene);
    let saved = decode(&encode(&edited).unwrap()).unwrap();
    ok(&mut e, json!({"action":"open","doc":saved}));
    assert_eq!(e.call(json!({"action":"scene"})), scene);
}

#[test]
fn skip_style_locks_only_and_reject_malformed_stamps_atomically() {
    let mut e = board();
    let d = document(&mut e);
    let (a, b, edge) = (&d["order"][0], &d["order"][1], &d["edges"][0]["id"]);
    ok(
        &mut e,
        json!({"action":"edit","ops":[
            {"op":"lock.patch","id":a,"patch":{"style":true}},
            {"op":"lock.patch","id":b,"patch":{"position":true,"params":true}},
            {"op":"lock.patch","id":edge,"patch":{"position":true}}
        ]}),
    );
    let before = document(&mut e);
    let style = json!({"strokePt":0.25});
    apply(&mut e, stamp(json!([a, b, edge]), style.clone()));
    let after = document(&mut e);
    assert_eq!(after["nodes"][0], before["nodes"][0]);
    assert_eq!(after["edges"], before["edges"]);
    assert_eq!(after["nodes"][1]["overrides"], style);
    assert_eq!(sample(&mut e, a)["ink"], g::INK);
    refused(
        &mut e,
        stamp(json!([a, edge]), style.clone()),
        "OBJECT_LOCKED",
    );
    refused(
        &mut e,
        stamp(json!([b, "lost"]), style.clone()),
        "NOT_FOUND",
    );
    for ids in [json!([]), json!([b, b]), json!([d["order"][2]])] {
        refused(&mut e, stamp(ids, style.clone()), "INVALID_INPUT");
    }
    for bad in [
        json!({}),
        json!({"size":120}),
        json!({"weight":450}),
        json!({"printScale":1}),
        json!({"strokePt":0}),
        json!({"strokePt":61}),
        json!({"strokePt":"1.5"}),
        json!({"ink":"url(#preview)","accent":"#123456"}),
    ] {
        refused(&mut e, stamp(json!([b]), bad), "INVALID_INPUT");
    }
}

#[test]
fn explicit_line_width_follows_publication_scale_and_subsequent_edits() {
    let mut e = board();
    let d = document(&mut e);
    let ids = json!([
        d["order"][0],
        d["order"][3],
        d["order"][6],
        d["edges"][0]["id"]
    ]);
    apply(&mut e, stamp(ids.clone(), json!({"strokePt":2})));
    apply(
        &mut e,
        json!({"op":"board.publication","profile":"single-85","mode":"scale","widthMm":85}),
    );
    for key in ids.as_array().unwrap() {
        assert_eq!(sample(&mut e, key)["strokePt"], 1);
    }
    apply(&mut e, stamp(ids.clone(), json!({"strokePt":0.75})));
    let s = e.call(json!({"action":"scene"}));
    for key in ids.as_array().unwrap() {
        let part = s["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| &p["id"] == key && p.get("sw").is_some())
            .unwrap();
        close(&part["sw"], 0.75 * g::PT);
    }
}

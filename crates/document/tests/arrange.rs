//! The same requests used by the Arrange panel, on a disposable artboard.
use scidraw_document::{Engine, Services};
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
fn ok(e: &mut Editor, mut req: Value) {
    req["revision"] = e.revision().into();
    let result = e.call(req);
    assert_eq!(result["status"], "ok", "{result}");
}
fn apply(e: &mut Editor, op: Value) {
    ok(e, json!({"action":"edit","ops":[op]}));
}
fn refused(e: &mut Editor, op: Value, code: &str) {
    let original = doc(e);
    let result = e.call(json!({"action":"edit","revision":e.revision(),"ops":[op]}));
    assert_eq!(result["code"], code, "{result}");
    assert_eq!(doc(e), original);
}
fn shapes() -> (Editor, [Value; 3]) {
    let mut e = Engine::new(Host);
    ok(&mut e, json!({"action":"init"}));
    ok(&mut e, json!({"action":"new"}));
    ok(
        &mut e,
        json!({"action":"edit","ops":[
            {"op":"node.create","type":"core.shape","bind":"$a","atMm":[10,10]},
            {"op":"node.create","type":"core.shape","bind":"$b","atMm":[40,35]},
            {"op":"node.resize","id":"$b","patch":{"w":20,"h":10}},
            {"op":"node.create","type":"core.shape","bind":"$c","atMm":[110,66]},
            {"op":"edge.connect","bind":"$line","from":["$a","out"],"to":["$b","in"]},
            {"op":"edge.setWaypoints","id":"$line","points":[[37,20],[37,39]]}
        ]}),
    );
    let d = doc(&mut e);
    (e, [0, 1, 2].map(|i| d["nodes"][i]["id"].clone()))
}

#[test]
fn group_only_changes_survive_history_and_archives() {
    let (mut e, [a, b, c]) = shapes();
    let old = doc(&mut e);
    apply(&mut e, json!({"op":"group.create","ids":[a,b]}));
    let inner = doc(&mut e)["groups"][0].clone();
    apply(&mut e, json!({"op":"group.create","ids":[b,c]}));
    let grouped = doc(&mut e);
    assert_eq!(grouped["groups"][1]["members"], json!([inner["id"], c]));
    for field in ["order", "nodes", "edges"] {
        assert_eq!(grouped[field], old[field]);
    }
    ok(&mut e, json!({"action":"undo"}));
    assert_eq!(doc(&mut e)["groups"], json!([inner]));
    ok(&mut e, json!({"action":"redo"}));
    assert_eq!(doc(&mut e)["groups"], grouped["groups"]);
    let restored = decode(&encode(&grouped).unwrap()).unwrap();
    ok(&mut e, json!({"action":"open","doc":restored}));
    apply(&mut e, json!({"op":"group.release","ids":[a,b,c]}));
    assert_eq!(doc(&mut e)["groups"], json!([inner]));
    apply(&mut e, json!({"op":"group.release","ids":[b]}));
    assert!(doc(&mut e).get("groups").is_none());
}

#[test]
fn group_move_scale_and_deep_duplicate_keep_manual_routes_and_membership() {
    let (mut e, [a, b, c]) = shapes();
    apply(&mut e, json!({"op":"group.create","ids":[a,b]}));
    apply(
        &mut e,
        json!({"op":"group.move","ids":[a],"anchor":b,"atMm":[42,38]}),
    );
    let moved = doc(&mut e);
    assert_eq!(moved["edges"][0]["points"], json!([[39, 23], [39, 42]]));
    assert_eq!(
        moved["nodes"][0]["frameMm"],
        json!({"x":12,"y":13,"w":24,"h":14})
    );
    apply(
        &mut e,
        json!({"op":"arrange.selection","ids":[b],"kind":"scale","factor":0.5}),
    );
    let scaled = doc(&mut e);
    assert_eq!(
        scaled["nodes"][0]["frameMm"],
        json!({"x":24.5,"y":21.75,"w":12,"h":7})
    );
    assert_eq!(
        scaled["nodes"][1]["frameMm"],
        json!({"x":39.5,"y":34.25,"w":10,"h":5})
    );
    assert_eq!(
        scaled["edges"][0]["points"],
        json!([[38, 26.75], [38, 36.25]])
    );
    apply(&mut e, json!({"op":"group.create","ids":[a,c]}));
    let grouped = doc(&mut e);
    apply(&mut e, json!({"op":"group.duplicate","ids":[c]}));
    let cloned = doc(&mut e);
    let [x, y, z] = [3, 4, 5].map(|i| &cloned["nodes"][i]["id"]);
    assert_eq!(cloned["groups"][2]["members"], json!([x, y]));
    assert_eq!(
        cloned["groups"][3]["members"],
        json!([cloned["groups"][2]["id"], z])
    );
    assert_eq!(cloned["edges"][1]["from"][0], *x);
    assert_eq!(cloned["edges"][1]["to"][0], *y);
    // An alternative slot may be needed to avoid covering existing ports.
    let f = &cloned["nodes"][3]["frameMm"];
    let dx = f["x"].as_f64().unwrap() - 24.5;
    let dy = f["y"].as_f64().unwrap() - 21.75;
    assert_ne!((dx, dy), (0., 0.));
    for (i, y) in [26.75, 36.25].into_iter().enumerate() {
        let point = &cloned["edges"][1]["points"][i];
        assert_eq!(point[0].as_f64(), Some(38. + dx));
        assert_eq!(point[1].as_f64(), Some(y + dy));
    }
    apply(&mut e, json!({"op":"group.delete","ids":[y]}));
    let deleted = doc(&mut e);
    for field in ["order", "nodes", "edges", "groups"] {
        assert_eq!(deleted[field], grouped[field]);
    }
    apply(&mut e, json!({"op":"object.delete","id":b}));
    let remaining = doc(&mut e);
    assert_eq!(remaining["groups"].as_array().unwrap().len(), 1);
    assert_eq!(remaining["groups"][0]["members"], json!([a, c]));
    assert_eq!(remaining["edges"], json!([]));
}

#[test]
fn position_and_connection_locks_keep_the_whole_edit_atomic() {
    let (mut e, [a, b, _]) = shapes();
    apply(&mut e, json!({"op":"group.create","ids":[a,b]}));
    let edge = doc(&mut e)["edges"][0]["id"].clone();
    for id in [b.clone(), edge] {
        apply(
            &mut e,
            json!({"op":"lock.patch","id":id,"patch":{"position":true}}),
        );
        for op in [
            json!({"op":"group.move","ids":[a],"anchor":a,"atMm":[12,13]}),
            json!({"op":"arrange.selection","ids":[b],"kind":"scale","factor":0.9}),
            json!({"op":"group.delete","ids":[a]}),
        ] {
            refused(&mut e, op, "OBJECT_LOCKED");
        }
        ok(&mut e, json!({"action":"undo"}));
    }
    refused(
        &mut e,
        json!({"op":"arrange.selection","ids":[a],"kind":"scale","factor":4}),
        "LAYOUT_BLOCKED",
    );
}

#[test]
fn alignment_and_distributions_respect_sizes_and_selection_order() {
    let (mut e, [a, b, c]) = shapes();
    for (kind, field, expected) in [
        ("left", "x", 10),
        ("hCenter", "x", 12),
        ("right", "x", 14),
        ("top", "y", 10),
        ("vCenter", "y", 12),
        ("bottom", "y", 14),
        ("sameWidth", "w", 24),
        ("sameHeight", "h", 14),
        ("distributeX", "x", 62),
        ("distributeY", "y", 40),
    ] {
        apply(
            &mut e,
            json!({"op":"arrange.selection","ids":[a,c,b],"kind":kind}),
        );
        assert_eq!(
            doc(&mut e)["nodes"][1]["frameMm"][field],
            expected,
            "{kind}"
        );
        ok(&mut e, json!({"action":"undo"}));
    }
    apply(
        &mut e,
        json!({"op":"arrange.selection","ids":[b,a,c],"kind":"sameSize"}),
    );
    let d = doc(&mut e);
    for n in d["nodes"].as_array().unwrap() {
        assert_eq!(n["frameMm"]["w"], 20);
        assert_eq!(n["frameMm"]["h"], 10);
    }
    apply(&mut e, json!({"op":"group.create","ids":[a,b]}));
    apply(
        &mut e,
        json!({"op":"arrange.selection","ids":[a,c],"kind":"right"}),
    );
    assert_eq!(doc(&mut e)["nodes"][2]["frameMm"]["x"], 40);
}

#[test]
fn graph_layout_follows_connections_and_cycles_use_a_grid() {
    let (mut e, [a, b, c]) = shapes();
    apply(
        &mut e,
        json!({"op":"edge.connect","from":[b,"out"],"to":[c,"in"]}),
    );
    let auto = json!({"op":"arrange.selection","ids":[c,b,a],"kind":"auto"});
    apply(&mut e, auto.clone());
    let sorted = doc(&mut e);
    let [x, y, z] = [0, 1, 2].map(|i| sorted["nodes"][i]["frameMm"]["x"].as_f64().unwrap());
    assert!(x + 24. < y && y + 20. < z);
    apply(
        &mut e,
        json!({"op":"edge.connect","from":[c,"out"],"to":[a,"in"]}),
    );
    apply(&mut e, auto);
    let fallback = doc(&mut e);
    ok(&mut e, json!({"action":"undo"}));
    apply(
        &mut e,
        json!({"op":"arrange.selection","ids":[c,b,a],"kind":"grid"}),
    );
    assert_eq!(doc(&mut e)["nodes"], fallback["nodes"]);
    assert_eq!(fallback["edges"][0]["routing"], "manual");
}

#[test]
fn detached_components_keep_snapshots_and_fixed_dimensions() {
    let (mut e, _) = shapes();
    let d = decode(include_bytes!(
        "../../../resources/examples/geology.scidraw"
    ))
    .unwrap();
    let ids: Vec<_> = d["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n.get("snapshot").is_some())
        .map(|n| &n["id"])
        .collect();
    assert!(ids.len() >= 2);
    ok(&mut e, json!({"action":"open","doc":d}));
    apply(&mut e, json!({"op":"group.create","ids":ids}));
    refused(
        &mut e,
        json!({"op":"arrange.selection","ids":ids,"kind":"scale","factor":0.8}),
        "LAYOUT_BLOCKED",
    );
    apply(&mut e, json!({"op":"group.duplicate","ids":ids}));
    let copy = doc(&mut e);
    let restored = decode(&encode(&copy).unwrap()).unwrap();
    assert_eq!(copy, restored);
}

#[test]
fn malformed_forests_reject_without_replacing_the_current_drawing() {
    let (mut e, [a, b, c]) = shapes();
    let original = doc(&mut e);
    for groups in [
        json!([{"id":"g","members":[a]}]),
        json!([{"id":"g","members":[a,"missing"]}]),
        json!([{"id":"g","members":[a,a]}]),
        json!([{"id":c,"members":[a,b]}]),
        json!([{"id":"g","members":["h",a]},{"id":"h","members":["g",b]}]),
        json!([{"id":"g","members":[a,b]},{"id":"h","members":[b,c]}]),
    ] {
        let mut invalid = original.clone();
        invalid["groups"] = groups;
        let result = e.call(json!({"action":"open","doc":invalid}));
        assert_eq!(result["status"], "rejected");
        assert_eq!(doc(&mut e), original);
    }
}

#[test]
fn mixed_size_demo_can_be_rearranged_without_resizing_any_object() {
    let mut e = Engine::new(Host);
    ok(&mut e, json!({"action":"init"}));
    let original = doc(&mut e);
    apply(
        &mut e,
        json!({"op":"arrange.selection","ids":original["order"],"kind":"auto"}),
    );
    let result = doc(&mut e);
    assert_ne!(original["nodes"], result["nodes"]);
    for (i, n) in result["nodes"].as_array().unwrap().iter().enumerate() {
        for dim in ["w", "h"] {
            assert_eq!(n["frameMm"][dim], original["nodes"][i]["frameMm"][dim]);
        }
    }
}

#[test]
fn whole_selection_scale_respects_style_locks_and_moves_text_with_its_group() {
    let mut e = Engine::new(Host);
    ok(&mut e, json!({"action":"init"}));
    let original = doc(&mut e);
    let [a, b] = [0, 1].map(|i| &original["nodes"][i]["id"]);
    apply(&mut e, json!({"op":"group.create","ids":[a,b]}));
    apply(
        &mut e,
        json!({"op":"lock.patch","id":b,"patch":{"style":true}}),
    );
    apply(
        &mut e,
        json!({"op":"arrange.selection","ids":[a],"kind":"scale","factor":0.5}),
    );
    let scaled = doc(&mut e);
    assert_eq!(scaled["nodes"][0]["overrides"]["size"], 6.5);
    assert_eq!(
        scaled["nodes"][1]["overrides"],
        original["nodes"][1]["overrides"]
    );
    assert_eq!(scaled["nodes"][0]["frameMm"]["w"], 29);
    assert_eq!(scaled["nodes"][1]["frameMm"]["w"], 28);
    refused(
        &mut e,
        json!({"op":"arrange.selection","ids":[a,b],"kind":"scale","factor":0.05}),
        "LAYOUT_BLOCKED",
    );
}

//! Publication sizing, palette assignment and sheet imports use the same
//! transactional API as the desktop. All samples live only in memory.
use scidraw_document::{Engine, Services};
use scidraw_storage::{decode, encode};
use serde_json::{json, Value};
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Default)]
struct Host(Rc<Cell<usize>>);
impl Services for Host {
    fn journal(&self, _: &Value) -> bool {
        self.0.set(self.0.get() + 1);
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
fn state(e: &mut Editor) -> Value {
    e.call(json!({"action":"state"}))
}
fn ok(e: &mut Editor, mut req: Value) {
    req["revision"] = e.revision().into();
    let reply = e.call(req);
    assert_eq!(reply["status"], "ok", "{reply}");
}
fn apply(e: &mut Editor, op: Value) {
    ok(e, json!({"action":"edit","ops":[op]}));
}
fn rejected(e: &mut Editor, mut req: Value) {
    let before = doc(e);
    req["revision"] = e.revision().into();
    let reply = e.call(req);
    assert_eq!(reply["status"], "rejected", "{reply}");
    assert_eq!(doc(e), before);
}
fn same_content(e: &mut Editor, expected: &Value) {
    let mut actual = doc(e);
    actual["revision"] = expected["revision"].clone();
    assert_eq!(&actual, expected);
}
fn figure() -> (Editor, Host) {
    let host = Host::default();
    let mut e = Engine::new(host.clone());
    ok(&mut e, json!({"action":"init"}));
    ok(&mut e, json!({"action":"new","width":170,"height":100}));
    ok(
        &mut e,
        json!({"action":"edit","ops":[
            {"op":"node.create","type":"core.shape","bind":"$a","atMm":[10,10]},
            {"op":"node.create","type":"core.shape","bind":"$b","atMm":[100,30]},
            {"op":"node.create","type":"core.text","bind":"$t","atMm":[10,70],"params":{"text":"Fig. 1"}},
            {"op":"style.patch","id":"$t","patch":{"size":14}},
            {"op":"edge.connect","bind":"$edge","from":["$a","out"],"to":["$b","in"]},
            {"op":"guide.add","axis":"x","mm":60}
        ]}),
    );
    (e, host)
}
fn publication(mode: &str) -> Value {
    json!({"op":"board.publication","mode":mode,"profile":"single-85","widthMm":85,"heightMm":80})
}

#[test]
fn draft_preview_scales_the_complete_figure_without_history_or_journal_writes() {
    let (mut e, host) = figure();
    let edge = doc(&mut e)["edges"][0]["id"].clone();
    apply(
        &mut e,
        json!({"op":"edge.setWaypoints","id":edge,"points":[[60,17],[60,37]]}),
    );
    let original = doc(&mut e);
    let view = state(&mut e);
    let checkpoints = host.0.get();
    let op = publication("scale");
    let draft = e.call(json!({"action":"draft","ops":[op]}));
    assert_eq!(
        draft["boards"][0],
        json!({"id":"b1","profile":"single-85","widthMm":85,"heightMm":50}),
        "{draft}"
    );
    assert_eq!(
        draft["nodes"][0]["frameMm"],
        json!({"x":5,"y":5,"w":12,"h":7})
    );
    assert_eq!(draft["nodes"][2]["overrides"]["size"], 7);
    assert_eq!(draft["nodes"][0]["overrides"]["printScale"], 0.5);
    assert_eq!(draft["edges"][0]["points"], json!([[30, 8.5], [30, 18.5]]));
    assert_eq!(draft["edges"][0]["printScale"], 0.5);
    assert_eq!(draft["guides"][0]["mm"], 30);
    assert_eq!(state(&mut e), view);
    assert_eq!(host.0.get(), checkpoints);
    let original_scene = e.call(json!({"action":"scene"}));
    apply(&mut e, op);
    same_content(&mut e, &draft);
    assert_eq!(host.0.get(), checkpoints + 1);
    let scene = e.call(json!({"action":"scene"}));
    let parts = scene["parts"].as_array().unwrap();
    for (kind, attr) in [("text", "size"), ("path", "sw")] {
        let index = parts
            .iter()
            .position(|p| p["kind"] == kind && p.get(attr).is_some())
            .unwrap();
        let large = original_scene["parts"][index][attr].as_f64().unwrap();
        assert_eq!(parts[index][attr].as_f64(), Some(large / 2.));
    }
    ok(&mut e, json!({"action":"undo"}));
    same_content(&mut e, &original);
    ok(&mut e, json!({"action":"redo"}));
    same_content(&mut e, &draft);
    let saved = doc(&mut e);
    assert_eq!(decode(&encode(&saved).unwrap()).unwrap(), saved);
}

#[test]
fn paper_changes_only_dimensions_while_reflow_preserves_shapes_and_font_sizes() {
    let (mut e, _) = figure();
    let original = doc(&mut e);
    let mut op = publication("paper");
    // Shrinking just the paper would clip an object. Both preview and commit must fail.
    for action in ["draft", "edit"] {
        rejected(&mut e, json!({"action":action,"ops":[op]}));
    }
    op["widthMm"] = json!(195);
    op["heightMm"] = json!(120);
    op["profile"] = json!("custom");
    apply(&mut e, op);
    let enlarged = doc(&mut e);
    assert_eq!(
        enlarged["boards"][0],
        json!({"id":"b1","profile":"custom","widthMm":195,"heightMm":120})
    );
    for key in ["nodes", "order", "edges", "guides"] {
        assert_eq!(enlarged[key], original[key]);
    }
    apply(&mut e, publication("reflow"));
    let reflowed = doc(&mut e);
    assert_eq!(reflowed["boards"][0]["heightMm"], 80);
    assert_eq!(reflowed["boards"][0]["widthMm"], 85);
    assert_ne!(reflowed["nodes"], original["nodes"]);
    for (i, node) in reflowed["nodes"].as_array().unwrap().iter().enumerate() {
        let prev = &original["nodes"][i];
        for field in ["overrides", "id", "params"] {
            assert_eq!(node[field], prev[field]);
        }
        for dimension in ["w", "h"] {
            assert_eq!(node["frameMm"][dimension], prev["frameMm"][dimension]);
        }
    }
    let a = &reflowed["nodes"][0]["id"];
    apply(
        &mut e,
        json!({"op":"lock.patch","id":a,"patch":{"style":true}}),
    );
    let scale =
        json!({"op":"board.publication","mode":"scale","profile":"double-170","widthMm":170});
    rejected(&mut e, json!({"action":"edit","ops":[scale]}));
}

#[test]
fn palette_assigns_colors_in_order_skipping_locks_and_unsuitable_targets() {
    let (mut e, _) = figure();
    let initial = doc(&mut e);
    let ids = &initial["order"];
    let edge = &initial["edges"][0]["id"];
    apply(
        &mut e,
        json!({"op":"lock.patch","id":ids[1],"patch":{"style":true}}),
    );
    let before = doc(&mut e);
    let colors = ["#114488", "#447722", "#995500"];
    let op = json!({"op":"palette.apply","ids":[],"field":"theme","colors":colors});
    apply(&mut e, op);
    let colored = doc(&mut e);
    assert_eq!(colored["nodes"][0]["overrides"]["accent"], colors[0]);
    assert_eq!(colored["nodes"][1], before["nodes"][1]);
    assert_eq!(colored["nodes"][2]["overrides"]["ink"], colors[1]);
    assert_eq!(colored["edges"][0]["color"], colors[2]);
    apply(
        &mut e,
        json!({"op":"palette.apply","ids":[ids[2],edge,ids[0]],"field":"fill","colors":colors}),
    );
    let filled = doc(&mut e);
    assert_eq!(filled["nodes"][0]["overrides"]["fill"], colors[0]);
    assert_eq!(filled["edges"], colored["edges"]);
    assert_eq!(filled["nodes"][2], colored["nodes"][2]);
    for bad in [
        json!({"ids":[ids[1]],"field":"theme","colors":colors}),
        json!({"ids":[ids[0],ids[0]],"field":"ink","colors":colors}),
        json!({"ids":[ids[0],"missing"],"field":"theme","colors":colors}),
        json!({"ids":[],"field":"theme","colors":["url(#external)"]}),
    ] {
        let mut invalid = bad;
        invalid["op"] = "palette.apply".into();
        rejected(&mut e, json!({"action":"edit","ops":[invalid]}));
    }
    ok(&mut e, json!({"action":"undo"}));
    same_content(&mut e, &colored);
    ok(&mut e, json!({"action":"undo"}));
    same_content(&mut e, &before);
}

fn sheet(doc: &Value, name: &str) -> Value {
    let mut data = doc.clone();
    data.as_object_mut().unwrap().retain(|key, _| {
        matches!(
            key.as_str(),
            "boards" | "nodes" | "edges" | "order" | "groups" | "guides"
        )
    });
    json!({"name":name,"content":data})
}

#[test]
fn import_rejects_every_sheet_if_any_is_invalid() {
    let (mut e, host) = figure();
    let original = doc(&mut e);
    let good = sheet(&original, "有效画板");
    let mut bad_order = good.clone();
    bad_order["content"]["order"][0] = "missing".into();
    let mut stale = good.clone();
    stale["content"]["edges"][0]["to"][0] = "missing".into();
    let mut malformed = good.clone();
    malformed["content"]["nodes"][0]["frameMm"]["h"] = json!(-1);
    let mut extra = good.clone();
    extra["content"]["pages"] = json!([]);
    let checkpoints = host.0.get();
    for bad in [
        json!(null),
        json!({"name":"   ","content":good["content"]}),
        json!({"name":"空","content":{}}),
        bad_order,
        stale,
        malformed,
        extra,
    ] {
        rejected(
            &mut e,
            json!({"action":"page","kind":"import","sheets":[good,bad]}),
        );
    }
    for rows in [vec![], vec![good; 65]] {
        rejected(
            &mut e,
            json!({"action":"page","kind":"import","sheets":rows}),
        );
    }
    assert_eq!(host.0.get(), checkpoints);
}

#[test]
fn multi_sheet_import_rekeys_all_references_and_undo_restores_the_original_book() {
    let (mut e, host) = figure();
    let ids = doc(&mut e)["order"].clone();
    apply(&mut e, json!({"op":"group.create","ids":[ids[0],ids[1]]}));
    let original = doc(&mut e);
    let a = sheet(&original, "图一");
    let b = sheet(&original, "图二");
    let checkpoints = host.0.get();
    ok(
        &mut e,
        json!({"action":"page","kind":"import","sheets":[a,b]}),
    );
    let imported = doc(&mut e);
    assert_eq!(host.0.get(), checkpoints + 1);
    let pages = imported["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 3);
    assert_eq!(pages[0]["content"], a["content"]);
    assert_eq!(pages[1]["id"], e.active_page_id());
    assert_eq!(pages[1]["name"], "图一");
    assert_eq!(pages[2]["name"], "图二");
    let next = &pages[2]["content"];
    assert_ne!(imported["order"], next["order"]);
    for page in [&imported, next] {
        assert_ne!(page["order"], ids);
        assert_eq!(page["edges"][0]["from"][0], page["order"][0]);
        assert_eq!(page["edges"][0]["to"][0], page["order"][1]);
        assert_eq!(
            page["groups"][0]["members"],
            json!([page["order"][0], page["order"][1]])
        );
        assert_eq!(page["guides"], original["guides"]);
        assert_eq!(page["nodes"][0]["boardId"], page["boards"][0]["id"]);
    }
    ok(
        &mut e,
        json!({"action":"page","kind":"switch","id":pages[2]["id"]}),
    );
    assert_eq!(doc(&mut e)["nodes"], next["nodes"]);
    ok(&mut e, json!({"action":"undo"}));
    same_content(&mut e, &original);
    ok(&mut e, json!({"action":"redo"}));
    same_content(&mut e, &imported);
    let saved = doc(&mut e);
    let reopened = decode(&encode(&saved).unwrap()).unwrap();
    ok(&mut e, json!({"action":"open","doc":reopened}));
    assert_eq!(doc(&mut e), saved);
    apply(&mut e, publication("scale"));
    let changed = doc(&mut e);
    assert_eq!(changed["boards"][0]["widthMm"], 85);
    assert_eq!(changed["pages"][0], pages[0]);
    assert_eq!(changed["pages"][2], pages[2]);
}

fn assert_scaled_parts(large: &Value, small: &Value) {
    let numbers = |path: &Value| {
        path.as_str()
            .unwrap()
            .split(|c: char| !c.is_ascii_digit() && !matches!(c, '.' | '-'))
            .filter(|s| !s.is_empty())
            .map(|s| s.parse::<f64>().unwrap())
            .collect::<Vec<_>>()
    };
    let large = large.as_array().unwrap();
    let small = small.as_array().unwrap();
    assert_eq!(large.len(), small.len());
    for (a, b) in large.iter().zip(small) {
        for field in ["id", "kind", "text", "fill", "stroke"] {
            assert_eq!(a[field], b[field]);
        }
        for field in ["x", "y", "w", "h", "size", "sw", "r"] {
            if let Some(v) = a[field].as_f64() {
                assert!(
                    (b[field].as_f64().unwrap() - v / 2.).abs() <= 0.001,
                    "{field}: {a} -> {b}"
                );
            }
        }
        if a.get("d").is_some() {
            let p = numbers(&a["d"]);
            let q = numbers(&b["d"]);
            assert_eq!(p.len(), q.len());
            for (x, y) in p.into_iter().zip(q) {
                assert!((x / 2. - y).abs() <= 0.001, "{} -> {}", a["d"], b["d"]);
            }
        }
    }
}
#[test]
fn regular_shapes_and_text_round_trip_through_print_scale_and_reopen() {
    let (mut e, _) = figure();
    ok(&mut e, json!({"action":"new","width":170,"height":130}));
    let shapes = [
        "core.strip",
        "core.block",
        "core.operator",
        "core.shape",
        "core.ellipse",
        "core.math",
        "core.matrix",
        "core.text",
        "core.lib-diamond",
        "core.lib-round-rect",
        "core.vector",
    ];
    let ops: Vec<Value> = shapes
        .iter()
        .enumerate()
        .map(|(i, kind)| {
            let at = if i == 0 {
                [12, 15]
            } else {
                [10 + ((i - 1) % 4) * 39, 50 + (i - 1) / 4 * 28]
            };
            let mut op = json!({"op":"node.create","type":kind,"atMm":at});
            if kind.starts_with("core.lib-") {
                op["params"] = json!({"title":"Au"});
            }
            op
        })
        .collect();
    ok(&mut e, json!({"action":"edit","ops":ops}));
    let before = e.call(json!({"action":"scene"}));
    apply(&mut e, publication("scale"));
    let small = e.call(json!({"action":"scene"}));
    assert_scaled_parts(&before["parts"], &small["parts"]);
    let reopened = decode(&encode(&doc(&mut e)).unwrap()).unwrap();
    ok(&mut e, json!({"action":"open","doc":reopened}));
    assert_eq!(e.call(json!({"action":"scene"})), small);
    apply(
        &mut e,
        json!({"op":"board.publication","mode":"scale","profile":"double-170","widthMm":170}),
    );
    assert_eq!(e.call(json!({"action":"scene"})), before);
}
#[test]
fn reverse_edges_and_flush_frames_follow_the_target_paper() {
    let (mut e, _) = figure();
    ok(&mut e, json!({"action":"new","width":170,"height":100}));
    ok(
        &mut e,
        json!({"action":"edit","ops":[
            {"op":"node.create","type":"core.shape","atMm":[30,10],"bind":"$a"},
            {"op":"node.create","type":"core.shape","atMm":[100,30],"bind":"$b"},
            {"op":"edge.connect","from":["$b","out"],"to":["$a","in"]}
        ]}),
    );
    let before = e.call(json!({"action":"scene"}));
    apply(&mut e, publication("scale"));
    let after = e.call(json!({"action":"scene"}));
    assert_scaled_parts(&before["parts"], &after["parts"]);
    ok(&mut e, json!({"action":"new","width":170,"height":100}));
    ok(
        &mut e,
        json!({"action":"edit","ops":[
            {"op":"node.create","type":"core.shape","atMm":[146.001,86.001],"bind":"$a"},
            {"op":"node.resize","id":"$a","patch":{"w":23.999,"h":13.999}}
        ]}),
    );
    apply(&mut e, publication("scale"));
    let f = &doc(&mut e)["nodes"][0]["frameMm"];
    assert_eq!(f["x"].as_f64().unwrap() + f["w"].as_f64().unwrap(), 85.);
    assert_eq!(f["y"].as_f64().unwrap() + f["h"].as_f64().unwrap(), 50.);
}

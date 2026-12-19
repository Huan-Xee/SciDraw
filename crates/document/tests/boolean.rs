//! Exercise boolean operations through the transaction API, including history.
use scidraw_document::{Engine, Services};
use scidraw_storage::{decode, encode};
use serde_json::{json, Value};
struct Host;
impl Services for Host {
    fn check(&self, _: &Value) -> Value {
        json!([])
    }
    fn journal(&self, _: &Value) -> bool {
        true
    }
}
type Editor = Engine<Host>;
fn ok(e: &mut Editor, mut req: Value) {
    req["revision"] = e.revision().into();
    let r = e.call(req);
    assert_eq!(r["status"], "ok", "{r}");
}
fn doc(e: &mut Editor) -> Value {
    e.call(json!({"action":"doc"}))
}
fn edit(e: &mut Editor, op: Value) {
    ok(e, json!({"action":"edit","ops":[op]}))
}
fn batch_refused(e: &mut Editor, ops: Value) -> Value {
    let before = doc(e);
    let reply = e.call(json!({"action":"edit","revision":e.revision(),"ops":ops}));
    assert_eq!(reply["status"], "rejected", "{reply}");
    assert_eq!(doc(e), before);
    reply["code"].clone()
}
fn refused(e: &mut Editor, op: Value) -> Value {
    batch_refused(e, json!([op]))
}
fn blank() -> Editor {
    let mut engine = Engine::new(Host);
    ok(&mut engine, json!({"action":"init"}));
    ok(&mut engine, json!({"action":"new"}));
    engine
}
fn add(e: &mut Editor, ty: &str, [x, y, w, h]: [f64; 4], params: Value) -> Value {
    ok(
        e,
        json!({"action":"edit","ops":[
            {"op":"node.create","bind":"$new","type":ty,"params":params,"atMm":[x,y]},
            {"op":"node.resize","id":"$new","patch":{"w":w,"h":h}}
        ]}),
    );
    doc(e)["order"].as_array().unwrap().last().unwrap().clone()
}
fn rect(e: &mut Editor, frame: [f64; 4]) -> Value {
    add(e, "core.shape", frame, json!({}))
}
fn op(kind: &str, ids: &[Value]) -> Value {
    json!({"op":"shape.boolean","kind":kind,"ids":ids})
}
fn result(e: &mut Editor) -> Value {
    let d = doc(e);
    let n = d["nodes"].as_array().unwrap().last().unwrap();
    assert_eq!(n["type"], "core.vector");
    scidraw_geometry::validate_params(n, None).unwrap();
    n.clone()
}

/// Signed area of the actual saved paths, independently of the clipping code.
/// Incorrectly wound holes add area and fail this assertion.
fn area(node: &Value) -> f64 {
    let path = node["params"]["d"].as_str().unwrap();
    let mut words = path.split_whitespace();
    let mut total = 0.;
    let mut start = [0.; 2];
    let mut last = start;
    while let Some(cmd) = words.next() {
        let next: [f64; 2] = match cmd {
            "M" | "L" => [0, 1].map(|_| words.next().unwrap().parse::<f64>().unwrap()),
            "Z" => start,
            _ => panic!("unexpected command {cmd}"),
        };
        if cmd == "M" {
            start = next
        } else {
            total += last[0] * next[1] - last[1] * next[0]
        }
        last = next;
    }
    (total / 2.).abs()
}

#[test]
fn real_geometry_paint_order_archive_and_undo() {
    for (kind, expected) in [
        ("union", 380.),
        ("difference", 140.),
        ("intersection", 60.),
        ("xor", 320.),
    ] {
        let mut e = blank();
        let a = rect(&mut e, [10., 10., 20., 10.]);
        let middle = rect(&mut e, [1., 1., 2., 2.]);
        let b = rect(&mut e, [20., 14., 20., 12.]);
        let front = rect(&mut e, [4., 1., 2., 2.]);
        edit(
            &mut e,
            json!({"op":"style.patch","id":a,"patch":{"fill":"#123456","accent":"#374858"}}),
        );
        let before = doc(&mut e);
        edit(&mut e, op(kind, &[a, b]));
        let after = doc(&mut e);
        let n = result(&mut e);
        assert_eq!(area(&n), expected, "{kind}");
        assert_eq!(n["overrides"]["fill"], "#123456");
        assert_eq!(n["overrides"]["accent"], "#374858");
        assert_eq!(after["order"], json!([middle, n["id"], front]));
        assert_eq!(after["nodes"].as_array().unwrap().len(), 3);
        assert_eq!(
            after["revision"].as_u64().unwrap(),
            before["revision"].as_u64().unwrap() + 1
        );
        ok(&mut e, json!({"action":"undo"}));
        let undone = doc(&mut e);
        ok(&mut e, json!({"action":"redo"}));
        let redone = doc(&mut e);
        for k in ["nodes", "edges", "order", "boards"] {
            assert_eq!(undone[k], before[k]);
            assert_eq!(redone[k], after[k]);
        }
        let saved = decode(&encode(&after).unwrap()).unwrap();
        ok(&mut e, json!({"action":"open","doc":saved}));
        assert_eq!(area(&result(&mut e)), expected);
    }
}

#[test]
fn overlapping_cuts_are_subtracted_once_and_hole_is_preserved() {
    let mut e = blank();
    let cut = rect(&mut e, [12., 12., 10., 10.]);
    let cut2 = rect(&mut e, [18., 12., 10., 10.]);
    let outer = rect(&mut e, [10., 10., 50., 40.]);
    edit(&mut e, op("difference", &[outer, cut, cut2]));
    let frame = result(&mut e);
    assert_eq!(area(&frame), 1840.);
    assert_eq!(
        frame["params"]["d"].as_str().unwrap().matches(" Z").count(),
        2
    );
    let inside = rect(&mut e, [16., 16., 5., 4.]);
    refused(
        &mut e,
        op("intersection", &[frame["id"].clone(), inside.clone()]),
    );
    edit(&mut e, op("union", &[frame["id"].clone(), inside]));
    assert_eq!(area(&result(&mut e)), 1860.);
}

#[test]
fn ellipses_scaled_beziers_and_plain_stencils() {
    for ty in [
        "core.ellipse",
        "core.vector",
        "core.lib-circle",
        "core.lib-round-rect",
        "core.lib-diamond",
        "core.lib-ring",
    ] {
        let mut e = blank();
        let big = rect(&mut e, [0., 0., 50., 50.]);
        let params = if ty == "core.vector" {
            json!({"d":"M 0 5 Q 0 0 5 0 C 10 0 10 2 10 5 L 10 10 L 0 10 Z","w":10,"h":10})
        } else {
            json!({})
        };
        let small = add(&mut e, ty, [10., 12., 20., 16.], params);
        edit(&mut e, op("intersection", &[small, big]));
        let n = result(&mut e);
        let a = area(&n);
        assert!(a > 75. && a < 320., "{ty}: {a}");
        if ty == "core.ellipse" {
            assert!((a - 80. * std::f64::consts::PI).abs() < 0.3);
            assert_eq!(n["frameMm"], json!({"x":10,"y":12,"w":20,"h":16}));
        }
        if ty == "core.vector" {
            assert_eq!(n["frameMm"], json!({"x":10,"y":12,"w":20,"h":16}));
            assert!(a > 280.);
        }
    }
}

#[test]
fn thin_fragment_keeps_its_real_size_on_the_board_edge() {
    let mut e = blank();
    let a = rect(&mut e, [146., 1., 10., 10.]);
    let b = rect(&mut e, [146., 1., 9.99, 10.]);
    edit(&mut e, op("difference", &[a, b]));
    let n = result(&mut e);
    assert_eq!(n["frameMm"]["x"], 155.95);
    assert_eq!(n["frameMm"]["w"], 0.05);
    assert!((area(&n) - 0.1).abs() < 1e-6);
}

#[test]
fn invalid_inputs_and_late_failures_leave_the_document_untouched() {
    let mut e = blank();
    let a = rect(&mut e, [5., 5., 10., 10.]);
    let b = rect(&mut e, [20., 5., 10., 10.]);
    let ids = [a.clone(), b.clone()];
    refused(&mut e, op("intersection", &ids));
    refused(&mut e, op("test", &ids));
    refused(&mut e, op("union", &[a.clone(), a.clone()]));
    refused(&mut e, op("union", &[a.clone(), "absent".into()]));
    let open = add(
        &mut e,
        "core.vector",
        [50., 5., 10., 10.],
        json!({"d":"M 0 0 L 10 0 L 0 10"}),
    );
    refused(&mut e, op("union", &[a.clone(), open]));
    let label = add(
        &mut e,
        "core.lib-square",
        [50., 20., 10., 10.],
        json!({"title":"需保留的文字"}),
    );
    refused(&mut e, op("union", &[a.clone(), label]));
    batch_refused(
        &mut e,
        json!([op("union",&ids),{"op":"node.rename","id":a,"name":"已删除"}]),
    );
    batch_refused(
        &mut e,
        json!([{"op":"node.resize","id":a,"patch":{"w":500}},op("union",&ids)]),
    );
    for field in ["position", "style", "params"] {
        edit(
            &mut e,
            json!({"op":"lock.patch","id":a,"patch":{(field):true}}),
        );
        assert_eq!(refused(&mut e, op("union", &ids)), "OBJECT_LOCKED");
        edit(
            &mut e,
            json!({"op":"lock.patch","id":a,"patch":{(field):false}}),
        );
    }
    edit(&mut e, json!({"op":"group.create","ids":ids}));
    refused(&mut e, op("union", &ids));
    edit(&mut e, json!({"op":"group.release","ids":ids}));
    edit(
        &mut e,
        json!({"op":"edge.connect","from":[a,"out"],"to":[b,"in"]}),
    );
    refused(&mut e, op("union", &ids));
}

#[test]
fn touching_and_identical_shapes_do_not_generate_spurious_slivers() {
    let mut e = blank();
    let a = rect(&mut e, [5., 5., 10., 10.]);
    let b = rect(&mut e, [15., 5., 10., 10.]);
    let c = rect(&mut e, [5., 5., 10., 10.]);
    refused(&mut e, op("intersection", &[a.clone(), b.clone()]));
    refused(&mut e, op("xor", &[a.clone(), c.clone()]));
    refused(&mut e, op("difference", &[a.clone(), c.clone()]));
    edit(&mut e, op("xor", &[b, a, c]));
    assert_eq!(area(&result(&mut e)), 100.);
}

#[test]
fn unrelated_locked_routes_are_not_changed_by_a_new_obstacle() {
    let mut e = blank();
    let from = rect(&mut e, [5., 20., 10., 10.]);
    let to = rect(&mut e, [110., 20., 10., 10.]);
    let top = rect(&mut e, [50., 2., 10., 10.]);
    let bottom = rect(&mut e, [50., 40., 10., 10.]);
    edit(
        &mut e,
        json!({"op":"edge.connect","from":[from,"out"],"to":[to,"in"]}),
    );
    let edge = doc(&mut e)["edges"][0]["id"].clone();
    edit(
        &mut e,
        json!({"op":"lock.patch","id":edge,"patch":{"position":true}}),
    );
    let union = op("union", &[top, bottom]);
    assert_eq!(refused(&mut e, union.clone()), "OBJECT_LOCKED");
    edit(
        &mut e,
        json!({"op":"lock.patch","id":edge,"patch":{"position":false}}),
    );
    edit(&mut e, union);
    assert_eq!(doc(&mut e)["edges"][0]["id"], edge);
}

#[test]
fn explicit_print_width_does_not_replace_the_base_pen() {
    let mut e = blank();
    let a = rect(&mut e, [30., 30., 40., 26.]);
    let b = rect(&mut e, [40., 38., 12., 12.]);
    edit(
        &mut e,
        json!({"op":"style.patch","id":a,"patch":{"strokePt":60,"printScale":0.5}}),
    );
    edit(&mut e, op("difference", &[a, b]));
    let mut n = result(&mut e);
    assert_eq!(n["overrides"]["strokePt"], 60);
    assert_eq!(n["params"]["sw"], 0.32);
    assert_eq!(
        scidraw_geometry::node_parts(&n).unwrap()[0]["sw"],
        60. * scidraw_geometry::PT
    );
    n["overrides"].as_object_mut().unwrap().remove("strokePt");
    assert_eq!(scidraw_geometry::node_parts(&n).unwrap()[0]["sw"], 0.16);
}

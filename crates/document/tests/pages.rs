//! End-to-end checks at the same document API used by the desktop workspace.
use scidraw_document::{Engine, Services};
use scidraw_storage::{decode, encode};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default, Clone)]
struct Host(Rc<RefCell<Option<Vec<Value>>>>);

impl Services for Host {
    fn journal(&self, doc: &Value) -> bool {
        if let Some(saved) = self.0.borrow_mut().as_mut() {
            saved.push(doc.clone());
            true
        } else {
            false
        }
    }
    fn check(&self, _: &Value) -> Value {
        json!([])
    }
}

type Editor = Engine<Host>;
fn demo() -> (Editor, Host) {
    let host = Host::default();
    host.0.replace(Some(vec![]));
    let mut e = Engine::new(host.clone());
    ok(&mut e, json!({"action":"init"}));
    (e, host)
}
fn ok(e: &mut Editor, mut msg: Value) {
    msg["revision"] = e.revision().into();
    let result = e.call(msg);
    assert_eq!(result["status"], "ok", "{result}");
}
fn doc(e: &mut Editor) -> Value {
    e.call(json!({"action":"doc"}))
}
fn state(e: &mut Editor) -> Value {
    e.call(json!({"action":"state"}))
}
fn switch(e: &mut Editor, id: &str) {
    let rev = e.revision();
    ok(e, json!({"action":"page","kind":"switch","id":id}));
    assert_eq!(e.active_page_id(), id);
    assert_eq!(e.revision(), rev);
}

#[test]
fn selection_and_content_are_page_local_but_history_and_saves_are_global() {
    let (mut e, host) = demo();
    let original = doc(&mut e);
    assert!(original.get("pages").is_none());
    let a = e.active_page_id().to_owned();
    ok(
        &mut e,
        json!({"action":"page","kind":"add","name":"数据","widthMm":80,"heightMm":40}),
    );
    let b = e.active_page_id().to_owned();
    assert_ne!(a, b);
    let view = state(&mut e);
    assert!(view["doc"].get("pages").is_none());
    assert_eq!(view["doc"]["nodes"], json!([]));
    assert_eq!(view["selected"], json!([]));
    assert_eq!(view["activePage"], b);
    assert_eq!(view["events"][0]["diff"]["deleted"], json!([]));
    assert_eq!(
        view["pages"][1],
        json!({"id":b,"name":"数据","widthMm":80,"heightMm":40})
    );
    ok(
        &mut e,
        json!({"action":"edit","ops":[{"op":"node.create","type":"core.shape","atMm":[8,9]}]}),
    );
    let saved = doc(&mut e);
    assert_eq!(host.0.borrow().as_ref().unwrap().last(), Some(&saved));
    assert_eq!(saved["nodes"][0]["boardId"], b);
    let second = saved["nodes"].clone();
    switch(&mut e, &a);
    assert_eq!(state(&mut e)["doc"]["nodes"], original["nodes"]);
    assert_eq!(host.0.borrow().as_ref().unwrap().len(), 2);
    assert_eq!(doc(&mut e)["pages"][1]["content"]["nodes"], second);
    ok(&mut e, json!({"action":"undo"}));
    assert_eq!(e.active_page_id(), b);
    assert_eq!(state(&mut e)["doc"]["nodes"], json!([]));
    ok(&mut e, json!({"action":"undo"}));
    assert_eq!(e.active_page_id(), a);
    let mut after = doc(&mut e);
    after["revision"] = 0.into();
    assert_eq!(after, original);
    ok(&mut e, json!({"action":"redo"}));
    switch(&mut e, &a);
    ok(&mut e, json!({"action":"redo"}));
    let mut redone = doc(&mut e);
    redone["revision"] = saved["revision"].clone();
    assert_eq!(redone, saved);
    let bytes = encode(&saved).unwrap();
    ok(
        &mut e,
        json!({"action":"open","doc":decode(&bytes).unwrap()}),
    );
    assert_eq!(doc(&mut e), saved);
    assert!(!state(&mut e)["undo"].as_bool().unwrap());
}

#[test]
fn duplication_rekeys_snapshot_refs_groups_and_links_without_touching_content() {
    let (mut e, _) = demo();
    let original = decode(include_bytes!(
        "../../../resources/examples/geology.scidraw"
    ))
    .unwrap();
    ok(&mut e, json!({"action":"open","doc":original}));
    let ids = &original["order"];
    ok(
        &mut e,
        json!({"action":"edit","ops":[
            {"op":"group.create","ids":ids},
            {"op":"guide.add","axis":"x","mm":12.25},
            {"op":"guide.add","axis":"y","mm":4}
        ]}),
    );
    let a = doc(&mut e);
    ok(
        &mut e,
        json!({"action":"page","kind":"duplicate","name":"快照副本"}),
    );
    let b = doc(&mut e);
    assert_eq!(b["guides"], a["guides"]);
    assert_ne!(b["groups"][0]["id"], a["groups"][0]["id"]);
    for idx in 0..2 {
        let key = &b["order"][idx];
        assert_ne!(key, &ids[idx]);
        assert!(b["groups"][0]["members"].as_array().unwrap().contains(key));
        assert_eq!(b["nodes"][idx]["snapshot"], a["nodes"][idx]["snapshot"]);
        assert_eq!(
            b["nodes"][idx]["snapshotRef"],
            format!("snapshots/{}.json", key.as_str().unwrap())
        );
    }
    for kind in ["from", "to"] {
        assert!(b["order"]
            .as_array()
            .unwrap()
            .contains(&b["edges"][0][kind][0]));
    }
    let bytes = encode(&b).unwrap();
    let decoded = decode(&bytes).unwrap();
    assert_eq!(decoded, b);
    ok(&mut e, json!({"action":"open","doc":decoded}));
    assert_eq!(doc(&mut e), b);
    switch(&mut e, a["boards"][0]["id"].as_str().unwrap());
    let restored = state(&mut e);
    assert_eq!(restored["doc"]["nodes"], a["nodes"]);
    assert_eq!(restored["doc"]["groups"], a["groups"]);
    assert_eq!(restored["doc"]["guides"], a["guides"]);
    let mut collision = b.clone();
    collision["nodes"][0]["snapshotRef"] = a["nodes"][0]["snapshotRef"].clone();
    assert!(encode(&collision).is_err());
}

#[test]
fn nested_group_and_guide_references_survive_duplicate_reorder_and_restore() {
    let (mut e, _) = demo();
    let a = e.active_page_id().to_owned();
    let ids = doc(&mut e)["order"].clone();
    ok(
        &mut e,
        json!({"action":"edit","ops":[
            {"op":"group.create","ids":[ids[0],ids[1]]},
            {"op":"group.create","ids":[ids[0],ids[2]]},
            {"op":"guide.add","axis":"x","mm":7}
        ]}),
    );
    ok(&mut e, json!({"action":"page","kind":"duplicate"}));
    let b = e.active_page_id().to_owned();
    let duplicate = doc(&mut e);
    assert!(duplicate["groups"][1]["members"]
        .as_array()
        .unwrap()
        .contains(&duplicate["groups"][0]["id"]));
    ok(
        &mut e,
        json!({"action":"page","kind":"rename","id":a,"name":"原稿"}),
    );
    ok(
        &mut e,
        json!({"action":"page","kind":"move","id":b,"index":0}),
    );
    assert_eq!(state(&mut e)["pages"][1]["name"], "原稿");
    ok(&mut e, json!({"action":"page","kind":"remove","id":b}));
    assert_eq!(e.active_page_id(), a);
    let rev = e.revision();
    let bad = e.call(json!({"action":"page","kind":"remove","revision":rev}));
    assert_eq!(bad["status"], "rejected");
    assert_eq!(e.revision(), rev);
    ok(&mut e, json!({"action":"undo"}));
    assert_eq!(e.active_page_id(), b);
    assert_eq!(state(&mut e)["doc"]["groups"], duplicate["groups"]);
    switch(&mut e, &a);
    ok(&mut e, json!({"action":"undo"}));
    ok(&mut e, json!({"action":"undo"}));
    let mut recovered = doc(&mut e);
    recovered["revision"] = duplicate["revision"].clone();
    assert_eq!(recovered, duplicate);
    for _ in 0..3 {
        ok(&mut e, json!({"action":"redo"}));
    }
    assert_eq!(e.active_page_id(), a);
    assert_eq!(state(&mut e)["pages"].as_array().unwrap().len(), 1);
    assert_eq!(state(&mut e)["pages"][0]["name"], "原稿");
}

#[test]
fn generated_copy_names_fit_the_limit_and_distinguish_repeated_duplicates() {
    let (mut e, _) = demo();
    let a = e.active_page_id().to_owned();
    let name = "长".repeat(198) + "🧪";
    ok(&mut e, json!({"action":"page","kind":"rename","name":name}));
    ok(&mut e, json!({"action":"page","kind":"duplicate","id":a}));
    ok(&mut e, json!({"action":"page","kind":"duplicate","id":a}));
    let list = state(&mut e)["pages"].clone();
    assert_eq!(list[0]["name"], name);
    assert_eq!(list[1]["name"], "长".repeat(195) + " 副本 2");
    assert_eq!(list[2]["name"], "长".repeat(197) + " 副本");
}

#[test]
fn invalid_inactive_content_never_replaces_the_open_document() {
    let (mut e, _) = demo();
    ok(&mut e, json!({"action":"page","kind":"add"}));
    let book = doc(&mut e);
    for pointer in [
        "/pages/0/content/boards/0/id",
        "/pages/0/content/nodes/0/boardId",
        "/pages/0/content/edges/0/to/0",
        "/pages/0/content/order",
        "/pages/0/name",
        "/pages/1/id",
    ] {
        let mut damaged = book.clone();
        *damaged.pointer_mut(pointer).unwrap() = json!("");
        assert_eq!(
            e.call(json!({"action":"open","doc":damaged}))["status"],
            "rejected",
            "{pointer}"
        );
        assert_eq!(doc(&mut e), book);
    }
    for (key, value) in [
        ("groups", json!([{"id":"g","members":["g","x"]}])),
        ("guides", json!([{"axis":"y","mm":999}])),
        ("pages", json!([])),
        ("revision", json!(21)),
    ] {
        let mut damaged = book.clone();
        damaged["pages"][0]["content"][key] = value;
        assert_eq!(
            e.call(json!({"action":"open","doc":damaged}))["status"],
            "rejected",
            "{key}"
        );
        assert_eq!(doc(&mut e), book);
    }
}

#[test]
fn failed_page_operations_or_journals_leave_navigation_and_redo_intact() {
    let (mut e, host) = demo();
    let a = e.active_page_id().to_owned();
    ok(&mut e, json!({"action":"page","kind":"add"}));
    let b = e.active_page_id().to_owned();
    let saved = doc(&mut e);
    ok(&mut e, json!({"action":"busy","id":"drag"}));
    assert_eq!(
        e.call(json!({"action":"page","kind":"switch","id":a,"revision":1}))["code"],
        "OBJECT_BUSY"
    );
    assert_eq!(e.call(json!({"action":"undo"}))["code"], "OBJECT_BUSY");
    assert_eq!(doc(&mut e), saved);
    ok(&mut e, json!({"action":"busy"}));
    for mut bad in [
        json!({"kind":"add","widthMm":0}),
        json!({"kind":"rename","name":"   "}),
        json!({"kind":"switch","id":"missing"}),
        json!({"kind":"move","index":2}),
    ] {
        bad["action"] = "page".into();
        bad["revision"] = 1.into();
        assert_eq!(e.call(bad)["status"], "rejected");
        assert_eq!(doc(&mut e), saved);
    }
    host.0.replace(None);
    for msg in [
        json!({"action":"undo"}),
        json!({"action":"page","kind":"remove","revision":1}),
        json!({"action":"edit","revision":1,"ops":[{"op":"node.create","type":"core.shape"}]}),
    ] {
        assert_eq!(e.call(msg)["code"], "FILE_ERROR");
        assert_eq!(doc(&mut e), saved);
        assert_eq!(e.active_page_id(), b);
    }
    host.0.replace(Some(vec![]));
    ok(&mut e, json!({"action":"undo"}));
    assert_eq!(e.active_page_id(), a);
    host.0.replace(None);
    assert_eq!(e.call(json!({"action":"redo"}))["code"], "FILE_ERROR");
    assert_eq!(e.active_page_id(), a);
    host.0.replace(Some(vec![]));
    ok(&mut e, json!({"action":"redo"}));
    assert_eq!(e.active_page_id(), b);
    assert_eq!(doc(&mut e)["pages"], saved["pages"]);
}

#[test]
fn agent_cannot_edit_page_metadata_or_follow_a_page_switch() {
    let (mut e, _) = demo();
    let a = e.active_page_id().to_owned();
    ok(&mut e, json!({"action":"page","kind":"add"}));
    switch(&mut e, &a);
    let key = doc(&mut e)["order"][0].clone();
    ok(&mut e, json!({"action":"select","ids":[key]}));
    ok(&mut e, json!({"action":"bridge","enabled":true}));
    let context = json!({"action":"remote","tool":"context","client":"test","args":{}});
    assert_eq!(e.call(context.clone())["code"], "PAIRING_REQUIRED");
    ok(
        &mut e,
        json!({"action":"allow","client":"test","mode":"apply"}),
    );
    let ctx = e.call(context.clone());
    assert_eq!(ctx["status"], "ok");
    for op in [
        "page.remove",
        "guide.add",
        "group.create",
        "arrange.selection",
    ] {
        let request = json!({"action":"remote","tool":"change","client":"test","args":{
            "documentId":ctx["documentId"],"apiVersion":1,"baseRevision":ctx["revision"],"requestId":op,
            "scope":ctx["scope"],"mode":"apply","ops":[{"op":op,"id":key}] }});
        assert_eq!(e.call(request)["code"], "SCOPE_DENIED");
    }
    let preview = json!({"action":"remote","tool":"change","client":"test","args":{
        "documentId":ctx["documentId"],"apiVersion":1,"baseRevision":ctx["revision"],"requestId":"rename",
        "scope":ctx["scope"],"mode":"preview","ops":[{"op":"node.setText","id":key,"text":"标题"}] }});
    assert_eq!(e.call(preview)["status"], "pending");
    let b = state(&mut e)["pages"][1]["id"].as_str().unwrap().to_owned();
    switch(&mut e, &b);
    let view = state(&mut e);
    for field in ["access", "pending", "selected", "proposals"] {
        assert_eq!(view[field], json!([]));
    }
    assert_eq!(e.call(context)["code"], "PAIRING_REQUIRED");
}

#[test]
fn fifty_deltas_round_trip_and_a_new_branch_clears_redo() {
    let (mut e, _) = demo();
    for i in 1..=55 {
        ok(
            &mut e,
            json!({"action":"edit","ops":[{"op":"document.rename","title":format!("标题{i}")}]}),
        );
    }
    for _ in 0..50 {
        ok(&mut e, json!({"action":"undo"}));
    }
    assert_eq!(doc(&mut e)["title"], "标题5");
    assert_eq!(e.call(json!({"action":"undo"}))["code"], "NO_HISTORY");
    for _ in 0..50 {
        ok(&mut e, json!({"action":"redo"}));
    }
    assert_eq!(doc(&mut e)["title"], "标题55");
    ok(&mut e, json!({"action":"undo"}));
    ok(
        &mut e,
        json!({"action":"page","kind":"rename","name":"图一"}),
    );
    assert_eq!(e.call(json!({"action":"redo"}))["code"], "NO_HISTORY");
}

fn many_texts(n: usize) -> Editor {
    let (mut e, _) = demo();
    let mut d = doc(&mut e);
    let proto = d["nodes"][0].clone();
    d["edges"] = json!([]);
    d["boards"][0]["widthMm"] = 1000.into();
    d["boards"][0]["heightMm"] = 1000.into();
    d["nodes"] = json!([]);
    d["order"] = json!([]);
    for i in 0..n {
        let mut node = proto.clone();
        let key = format!("title{i}");
        node["id"] = key.clone().into();
        node["frameMm"] = json!({"x":2+i%32*30,"y":2+i/32*30,"w":28,"h":12});
        d["nodes"].as_array_mut().unwrap().push(node);
        d["order"].as_array_mut().unwrap().push(key.into());
    }
    ok(&mut e, json!({"action":"open","doc":d}));
    e
}
fn preview_session(e: &mut Editor, ids: Value) -> Value {
    ok(e, json!({"action":"select","ids":ids}));
    ok(e, json!({"action":"bridge","enabled":true}));
    let c = json!({"action":"remote","tool":"context","client":"paper","args":{}});
    assert_eq!(e.call(c.clone())["code"], "PAIRING_REQUIRED");
    ok(
        e,
        json!({"action":"allow","client":"paper","mode":"preview"}),
    );
    e.call(c)
}
#[test]
fn reads_are_complete_or_explicitly_paged_inside_the_grant() {
    let mut e = many_texts(51);
    let ids: Vec<_> = (0..50).map(|i| format!("title{i}")).collect();
    let ctx = preview_session(&mut e, json!(ids));
    assert_eq!(ctx["selection"].as_array().unwrap().len(), 50);
    let mut read =
        |args: Value| e.call(json!({"action":"remote","client":"paper","tool":"read","args":args}));
    let all = read(json!({"ids":ids}));
    assert_eq!(all["objects"].as_array().unwrap().len(), 50);
    assert_eq!(all["total"], 50);
    assert_eq!(all["truncated"], false);
    let page = read(json!({"limit":40}));
    assert_eq!(page["nextOffset"], 40);
    assert_eq!(page["truncated"], true);
    let tail = read(json!({"limit":40,"offset":page["nextOffset"]}));
    assert_eq!(tail["objects"][0]["id"], "title40");
    assert_eq!(tail["objects"].as_array().unwrap().len(), 10);
    assert!(tail["nextOffset"].is_null());
    assert_eq!(read(json!({"limit":0}))["code"], "INVALID_INPUT");
    assert_eq!(
        read(json!({"ids":["title0","title50"],"limit":1}))["code"],
        "SCOPE_DENIED"
    );
}
#[test]
fn approval_preview_survives_large_pages_and_expires_after_an_edit() {
    for n in [100, 101, 400] {
        let mut e = many_texts(n);
        let ctx = preview_session(&mut e, json!(["title0"]));
        let request = json!({"action":"remote","client":"paper","tool":"change","args":{
          "documentId":ctx["documentId"],"apiVersion":1,"baseRevision":ctx["revision"],"requestId":"title",
          "scope":ctx["scope"],"mode":"preview","ops":[{"op":"node.setText","id":"title0","text":"核对"}]}});
        assert_eq!(e.call(request)["status"], "pending");
        let s = state(&mut e);
        let p = &s["proposals"][0];
        assert_eq!(p["valid"], true);
        assert_eq!(p["preview"]["nodes"][0]["params"]["text"], "核对");
        assert_ne!(s["doc"]["nodes"][0]["params"]["text"], "核对");
        ok(
            &mut e,
            json!({"action":"edit","ops":[{"op":"document.rename","title":"Changed"}]}),
        );
        let s = state(&mut e);
        assert_ne!(s["proposals"][0]["valid"], true);
        assert!(s["proposals"][0]["preview"].is_null());
    }
}

#[test]
fn selection_delta_is_independent_of_unselected_content_and_expires_grants() {
    let mut e = many_texts(500);
    let c = preview_session(&mut e, json!(["title0"]));
    assert!(!e.expire_access());
    ok(&mut e, json!({"action":"select","ids":["title1"]}));
    let s = e.selection_delta();
    assert_eq!(s["access"][0]["valid"], false);
    assert_ne!(s["selectionVersion"], c["selectionVersion"]);
    assert_eq!(s["selected"], json!(["title1"]));
    for key in ["catalog", "events", "doc", "proposals"] {
        assert!(s.get(key).is_none());
    }
    assert!(s.to_string().len() < 512);
    assert!(state(&mut e).to_string().len() > 100_000);
}

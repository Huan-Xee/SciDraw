//! Exercise the same dispatch as the bridge in private, disposable workspaces.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
struct Scratch(PathBuf);
impl Scratch {
    fn setup() -> (Self, Workspace) {
        let root = Self(std::env::temp_dir().join(format!("scidraw-transfer-{}", Uuid::new_v4())));
        let mut w = Workspace::new(&root.0).unwrap();
        w.call(json!({"action":"bridge","enabled":true})).unwrap();
        (root, w)
    }
    fn pair(&self, w: &mut Workspace, who: &str, permissions: Value) -> Value {
        assert_eq!(
            remote(w, who, "context", json!({}))["code"],
            "PAIRING_REQUIRED"
        );
        w.grant(
            json!({"action":"allow","client":who,"mode":"apply","permissions":permissions}),
            Some(&self.0),
        )
        .unwrap();
        remote(w, who, "context", json!({}))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn remote(w: &mut Workspace, who: &str, tool: &str, args: Value) -> Value {
    w.call(json!({"action":"remote","client":who,"tool":tool,"args":args}))
        .unwrap()
}
fn args(ctx: &Value, mut options: Value) -> Value {
    for k in ["documentId", "revision", "selectionVersion"] {
        options[k] = ctx[k].clone();
    }
    options
}
fn commit(r: &Value) {
    assert_eq!(r["status"], "committed", "{r}");
}
#[test]
fn new_drafts_bind_once_and_guard_unsaved_artwork() {
    let (root, mut w) = Scratch::setup();
    w.install(GEO).unwrap();
    let ctx = root.pair(&mut w, "a", json!({"create":true,"save":true}));
    root.pair(&mut w, "other", json!({"preview":true}));
    let original = w.doc();
    let missing = remote(
        &mut w,
        "a",
        "create",
        args(&ctx, json!({"requestId":"bad","templateType":"no/such"})),
    );
    assert_eq!(missing["code"], "PLUGIN_MISSING");
    assert_eq!(original, w.doc());
    let draft = args(
        &ctx,
        json!({"requestId":"draft","title":"Thermal Δ","templateType":"org.example.geology@1.0.0/sampling"}),
    );
    let new = remote(&mut w, "a", "create", draft.clone());
    commit(&new);
    assert_ne!(new["documentId"], ctx["documentId"]);
    assert!(w.dirty && w.location.is_none());
    assert_eq!(w.recovery().unwrap().unwrap(), w.doc());
    assert_eq!(new, remote(&mut w, "a", "create", draft));
    assert_eq!(
        new,
        remote(&mut w, "a", "result", json!({"requestId":"draft"}))
    );
    assert_eq!(
        remote(&mut w, "other", "context", json!({}))["code"],
        "PAIRING_REQUIRED"
    );
    let ctx = remote(&mut w, "a", "context", json!({}));
    assert!(ctx["selection"].as_array().unwrap().len() > 1);
    assert_eq!(ctx["permissions"]["saveTarget"], "new");
    let before = w.doc();
    let refused = remote(
        &mut w,
        "a",
        "create",
        args(&ctx, json!({"requestId":"replace"})),
    );
    assert_eq!(refused["code"], "UNSAVED_CHANGES");
    assert_eq!(w.doc(), before);
    let first = args(
        &ctx,
        json!({"requestId":"first","fileName":"论文","directoryHandle":ctx["permissions"]["directoryHandle"]}),
    );
    let saved = remote(&mut w, "a", "save", first.clone());
    commit(&saved);
    assert!(!w.dirty && w.recovery().unwrap().is_none());
    assert_eq!(saved, remote(&mut w, "a", "save", first));
    let file = root.0.join("论文.scidraw");
    assert_eq!(storage::decode(&fs::read(&file).unwrap()).unwrap(), before);
    let blank = remote(
        &mut w,
        "a",
        "create",
        args(
            &ctx,
            json!({"requestId":"blank","widthMm":180,"heightMm":120}),
        ),
    );
    commit(&blank);
    let context = remote(&mut w, "a", "context", json!({}));
    assert_eq!(context["board"]["widthMm"], 180);
    assert_eq!(context["permissions"]["saveTarget"], "new");
    assert_eq!(context["scope"]["allowCreate"], true);
    let clobber = remote(
        &mut w,
        "a",
        "save",
        args(
            &context,
            json!({"requestId":"clobber","fileName":"论文.scidraw","directoryHandle":context["permissions"]["directoryHandle"]}),
        ),
    );
    assert_eq!(clobber["code"], "EXPORT_EXISTS");
    assert_eq!(storage::decode(&fs::read(file).unwrap()).unwrap(), before);
}
#[test]
fn preview_is_scoped_to_grant_and_the_owners_live_proposal() {
    let (root, mut w) = Scratch::setup();
    let ctx = root.pair(&mut w, "a", json!({"preview":true}));
    root.pair(&mut w, "b", json!({"preview":true}));
    let before = w.doc();
    let strip = ctx["selection"][0]["id"].clone();
    let svg = remote(&mut w, "a", "preview", args(&ctx, json!({"format":"svg"})));
    assert_eq!(svg["objects"].as_array().unwrap().len(), 1);
    assert_eq!(svg["objects"][0]["id"], strip);
    let xml = String::from_utf8(STANDARD.decode(svg["data"].as_str().unwrap()).unwrap()).unwrap();
    assert!(xml.contains("12") && !xml.contains("Multi-origin") && !xml.contains("输入序列"));
    let outside = args(&ctx, json!({"ids":[before["nodes"][0]["id"]]}));
    assert_eq!(
        remote(&mut w, "a", "preview", outside)["code"],
        "SCOPE_DENIED"
    );
    let op = json!({"apiVersion":1,"requestId":"try","documentId":ctx["documentId"],"baseRevision":ctx["revision"],"mode":"preview","scope":ctx["scope"],
    "ops":[{"op":"node.setParams","id":strip,"patch":{"highlight":7}}]});
    let pending = remote(&mut w, "a", "change", op);
    assert_eq!(pending["status"], "pending", "{pending}");
    let candidate = args(&ctx, json!({"proposalId":"try"}));
    assert_eq!(
        remote(&mut w, "b", "preview", candidate.clone())["code"],
        "STALE_PREVIEW"
    );
    let png = remote(&mut w, "a", "preview", candidate.clone());
    assert_eq!(png["status"], "ok", "{png}");
    assert!(png["widthPx"].as_u64().unwrap() <= 960);
    assert!(STANDARD
        .decode(png["data"].as_str().unwrap())
        .unwrap()
        .starts_with(b"\x89PNG"));
    assert_eq!(
        remote(&mut w, "a", "cancel", json!({"requestId":"try"}))["status"],
        "cancelled"
    );
    assert_eq!(
        remote(&mut w, "a", "preview", candidate)["code"],
        "STALE_PREVIEW"
    );
    assert_eq!(w.doc(), before);
    assert!(!w.dirty);
}
#[test]
fn capabilities_are_separate_revocable_and_bound_to_a_revision() {
    let (root, mut w) = Scratch::setup();
    let ctx = root.pair(&mut w, "x", json!({}));
    for (tool, a) in [
        ("save", json!({"requestId":"s"})),
        ("create", json!({"requestId":"c"})),
        ("preview", json!({})),
        (
            "export",
            json!({"requestId":"e","fileName":"test.pdf","format":"pdf","directoryHandle":"forged"}),
        ),
    ] {
        assert_eq!(
            remote(&mut w, "x", tool, args(&ctx, a))["code"],
            "SCOPE_DENIED"
        );
    }
    w.call(json!({"action":"deny","client":"x"})).unwrap();
    assert!(w.grants.is_empty());
    let ctx = root.pair(&mut w, "x", json!({"export":true}));
    let folder = ctx["permissions"]["directoryHandle"].clone();
    for (i, (name, handle, code)) in [
        ("../escape.pdf", folder.clone(), "INVALID_INPUT"),
        ("copy.pdf", json!("forged"), "SCOPE_DENIED"),
        ("bad.png", folder.clone(), "INVALID_INPUT"),
    ]
    .into_iter()
    .enumerate()
    {
        let request = args(
            &ctx,
            json!({"requestId":i.to_string(),"directoryHandle":handle,"fileName":name,"format":"pdf"}),
        );
        assert_eq!(remote(&mut w, "x", "export", request)["code"], code);
    }
    for format in ["pdf", "svg", "png"] {
        let mut request = args(
            &ctx,
            json!({"requestId":format,"directoryHandle":folder,"fileName":"fig","format":format}),
        );
        let reply = remote(&mut w, "x", "export", request.clone());
        commit(&reply);
        assert_eq!(reply, remote(&mut w, "x", "export", request.clone()));
        assert_eq!(
            reply,
            remote(&mut w, "x", "result", json!({"requestId":format}))
        );
        assert_eq!(
            reply["bytes"],
            fs::metadata(root.0.join(format!("fig.{format}")))
                .unwrap()
                .len()
        );
        if format == "png" {
            assert_eq!(reply["widthPx"], 3685);
            assert_eq!(reply["heightPx"], 2268);
        }
        request["fileName"] = "other".into();
        assert_eq!(
            remote(&mut w, "x", "export", request.clone())["code"],
            "REQUEST_ID_REUSED"
        );
        request["requestId"] = "stale".into();
        request["revision"] = 500.into();
        assert_eq!(
            remote(&mut w, "x", "export", request)["code"],
            "REVISION_CONFLICT"
        );
    }
    assert!(!w.dirty);
    w.call(json!({"action":"select","ids":[]})).unwrap();
    assert_eq!(
        remote(
            &mut w,
            "x",
            "export",
            args(
                &ctx,
                json!({"requestId":"stale","directoryHandle":folder,"fileName":"stale","format":"pdf"})
            )
        )["code"],
        "SELECTION_CHANGED"
    );
    assert!(!root.0.join("stale.pdf").exists());
}
#[test]
fn bound_save_never_follows_save_as_or_external_changes() {
    let (root, mut w) = Scratch::setup();
    let path = root.0.join("test.scidraw");
    w.save(&path).unwrap();
    let ctx = root.pair(&mut w, "a", json!({"save":true}));
    assert_eq!(ctx["permissions"]["saveTarget"], "bound");
    assert!(ctx["permissions"].get("directoryHandle").is_none());
    commit(&remote(
        &mut w,
        "a",
        "save",
        args(&ctx, json!({"requestId":"s1"})),
    ));
    fs::write(&path, b"new user data").unwrap();
    assert_eq!(
        remote(&mut w, "a", "save", args(&ctx, json!({"requestId":"s2"})))["code"],
        "FILE_CONFLICT"
    );
    assert_eq!(fs::read(&path).unwrap(), b"new user data");
    w.save(&root.0.join("other.scidraw")).unwrap();
    assert_eq!(
        remote(&mut w, "a", "save", args(&ctx, json!({"requestId":"s3"})))["code"],
        "FILE_CONFLICT"
    );
}

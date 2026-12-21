use scidraw_bridge::contract::{invalid, parse, schema, tools, LIMIT};
use serde_json::{json, Value};

fn example(section: &str) -> Value {
    manual_example(include_str!("../../../科研绘图软件开发说明书.md"), section)
}

fn manual_example(manual: &str, section: &str) -> Value {
    // Windows editors may also produce CRLF before Git normalizes the file.
    let manual = manual.replace("\r\n", "\n");
    let (_, after) = manual.split_once(&format!("### {section} ")).unwrap();
    let (_, code) = after.split_once("\x60\x60\x60json\n").unwrap();
    let (content, _) = code.split_once("\n\x60\x60\x60").unwrap();
    parse(content.as_bytes()).unwrap()
}

#[test]
fn examples_from_a_crlf_manual_match_the_checked_in_contract() {
    let crlf = include_str!("../../../科研绘图软件开发说明书.md")
        .lines()
        .collect::<Vec<_>>()
        .join("\r\n");
    for section in ["7.3", "7.6"] {
        assert_eq!(manual_example(&crlf, section), example(section));
    }
}

#[test]
fn contracts_match_manual_and_bundled_examples() {
    for (section, bytes) in [
        (
            "7.3",
            &include_bytes!("../../../resources/examples/change.json")[..],
        ),
        (
            "7.6",
            &include_bytes!("../../../resources/examples/branch-preview.json")[..],
        ),
    ] {
        let request = example(section);
        assert_eq!(parse(bytes).unwrap(), request);
        assert_eq!(invalid("change", &request), None);
    }
    assert_eq!(tools().len(), 13);
    for t in tools() {
        let name = t["name"]
            .as_str()
            .unwrap()
            .strip_prefix("scidraw_")
            .unwrap();
        assert_eq!(schema(name), Some(&t["inputSchema"]));
        assert_eq!(
            t["annotations"]["readOnlyHint"],
            !matches!(
                name,
                "change" | "undo" | "cancel" | "create" | "save" | "export"
            )
        );
    }
    assert_eq!(
        invalid("shell", &json!({})).unwrap()["code"],
        "INVALID_TOOL"
    );
}

#[test]
fn strict_json_rejects_invalid_utf8_duplicate_keys_and_excessive_nesting() {
    for data in [
        &br#"{"x":{"id":1,"\u0069d":2}}"#[..],
        br#"{"x":1e400}"#,
        br#"{"x":true}{}"#,
        br#"null"#,
        br#"[1]"#,
        b"{\"k\":\"\xff\"}",
    ] {
        assert!(parse(data).is_none());
    }
    assert!(parse(br#"{"x":[{"id":"} \""},{"id":"{"}]}"#).is_some());
    let deep = format!("{{\"x\":{}0{}}}", "[".repeat(64), "]".repeat(64));
    assert!(parse(deep.as_bytes()).is_none());
}

#[test]
fn batch_scope_types_and_allowed_operations() {
    let sample = example("7.3");
    for (key, value) in [
        ("baseRevision", json!(false)),
        ("apiVersion", json!(true)),
        ("baseRevision", json!(9_007_199_254_740_992u64)),
        ("requestId", json!("")),
        ("mode", json!("force")),
        ("checks", json!(["unknown"])),
        (
            "scope",
            json!({"boardId":"b1","edgePolicy":"incident-routes","nodeIds":["n12"]}),
        ),
        (
            "scope",
            json!({"boardId":"b1","edgePolicy":"incident-routes","nodeIds":[],"edgeIds":["e1"]}),
        ),
        ("ops", json!([])),
        (
            "ops",
            Value::Array(vec![
                json!({"op":"node.setText","id":"n12","text":"x"});
                201
            ]),
        ),
        (
            "ops",
            json!([{"op":"node.move","id":"n12","atMm":[1,2],"lock":false}]),
        ),
        (
            "ops",
            json!([{"op":"node.setParams","id":"n12","patch":{}}]),
        ),
        (
            "ops",
            json!([{"op":"node.move","id":"n12","atMm":[true,2]}]),
        ),
        (
            "ops",
            json!([{"op":"layout.reflow","targetIds":["n12"],"preserveManual":false}]),
        ),
        ("ops", json!([{"op":"unavailable"}])),
    ] {
        let mut invalid_request = sample.clone();
        invalid_request[key] = value;
        assert_eq!(
            invalid("change", &invalid_request).unwrap()["code"],
            "INVALID_REQUEST"
        );
    }
}

#[test]
fn limit_includes_encoded_json_envelope() {
    let overhead = br#"{"query":""}"#.len();
    let valid = json!({"query":"a".repeat(LIMIT-overhead)});
    assert_eq!(invalid("catalog", &valid), None);
    let too_big = json!({"query":"a".repeat(LIMIT-overhead+1)});
    assert_eq!(
        invalid("catalog", &too_big).unwrap()["code"],
        "INVALID_REQUEST"
    );
}

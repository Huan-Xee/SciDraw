//! Exercise the actual installed command path and two independent stdio
//! processes on a disposable namespace, never a running workbench.
#![cfg(target_os = "macos")]

use scidraw_bridge::contract::{parse, reject, tools, PROTOCOL_VERSION};
use scidraw_bridge::Bridge;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

const CLI: &str = env!("CARGO_BIN_EXE_scidraw");
const SAMPLE: &[u8] = include_bytes!("../../../resources/examples/change.json");

fn instance() -> String {
    // Two test threads can read the same wall-clock timestamp. Keep every
    // listener isolated even when the system clock has coarse resolution.
    static SEQUENCE: AtomicU32 = AtomicU32::new(1);
    let nonce = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("test-{:x}-{nonce:x}", std::process::id())
}

fn launch(bin: &Path, endpoint: &str, args: &[&str], stdin: &[u8], exit: i32) -> Vec<u8> {
    assert!(!endpoint.is_empty());
    let mut child = Command::new(bin)
        .env("SCIDRAW_BRIDGE_INSTANCE", endpoint)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(exit),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    output.stdout
}

fn cli(endpoint: &str, args: &[&str], stdin: &[u8], exit: i32) -> Value {
    parse(&launch(Path::new(CLI), endpoint, args, stdin, exit)).unwrap()
}

fn stdio(endpoint: &str, input: &[u8]) -> Vec<Value> {
    launch(Path::new(CLI), endpoint, &["mcp", "--stdio"], input, 0)
        .split(|b| *b == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| parse(line).unwrap())
        .collect()
}

fn mcp_session(endpoint: &str, prefix: &str) -> Value {
    let sample = parse(SAMPLE).unwrap();
    let messages = [
        json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":PROTOCOL_VERSION,"capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":format!("{prefix}context")}}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":format!("{prefix}change"),"arguments":sample}}),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":format!("{prefix}changes"),"arguments":{"since":41,"documentId":"doc-7"}}}),
    ];
    let input = messages.map(|m| m.to_string()).join("\n");
    let replies = stdio(endpoint, input.as_bytes());
    assert_eq!(replies.len(), 5);
    assert_eq!(replies[0]["result"]["protocolVersion"], PROTOCOL_VERSION);
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], "scidraw");
    assert_eq!(replies[1]["result"]["tools"], json!(tools()));
    for reply in &replies[2..] {
        let result = &reply["result"];
        let structured = &result["structuredContent"];
        let text = result["content"][0]["text"].as_str().unwrap();
        assert_eq!(&parse(text.as_bytes()).unwrap(), structured);
        assert_eq!(result["isError"], structured["status"] == "rejected");
    }
    let id = replies[2]["result"]["structuredContent"]["client"].clone();
    assert!(id.as_str().unwrap().starts_with("MCP-"));
    assert_eq!(replies[3]["result"]["structuredContent"]["client"], id);
    assert_eq!(replies[3]["result"]["structuredContent"]["args"], sample);
    assert_eq!(
        replies[4]["result"]["structuredContent"]["code"],
        "REVISION_CONFLICT"
    );
    id
}

fn channel(bin: &Path) {
    let name = instance();
    let calls = Arc::new(Mutex::new(vec![]));
    let log = calls.clone();
    let handler = move |client: String, tool: String, args: Value| {
        assert!(scidraw_bridge::is_test_client(&client, std::process::id()));
        assert!(!scidraw_bridge::is_test_client(
            &client,
            std::process::id() + 1
        ));
        log.lock().unwrap().push(tool.clone());
        if tool == "changes" {
            assert_eq!(args, json!({"documentId":"doc-7","since":41}));
            return reject("REVISION_CONFLICT", "版本已改变");
        }
        json!({"status":"ok","client":client,"tool":tool,"args":args})
    };
    let call =
        |args: &[&str], stdin: &[u8], exit| parse(&launch(bin, &name, args, stdin, exit)).unwrap();
    assert_eq!(call(&["doctor"], &[], 6)["reachable"], false);
    let mut bridge = Bridge::start_at(&name, bin, handler.clone()).unwrap();
    assert!(Bridge::start_at(&name, bin, handler.clone()).is_err());
    let first = call(&["context", "--json"], &[], 0);
    assert!(first["client"].as_str().unwrap().starts_with("CLI-"));
    let next = call(&["change", "--stdin", "--json"], SAMPLE, 0);
    assert_eq!(next["client"], first["client"]);
    assert_eq!(next["args"], parse(SAMPLE).unwrap());
    let rejected = call(&["changes", "--document", "doc-7", "--since", "41"], &[], 4);
    assert_eq!(rejected["code"], "REVISION_CONFLICT");

    if bin == Path::new(CLI) {
        let first_mcp = mcp_session(&name, "scidraw_");
        let other_mcp = mcp_session(&name, "scidraw_");
        assert_ne!(first_mcp, other_mcp);
        assert_ne!(first_mcp, mcp_session(&name, "sfig_"));
        assert_eq!(
            *calls.lock().unwrap(),
            ["context", "change", "changes"].repeat(4)
        );
    }

    bridge.stop();
    bridge.stop();
    assert_eq!(call(&["doctor"], &[], 6)["code"], "APP_UNAVAILABLE");
    let fresh = Bridge::start_at(&name, bin, handler.clone()).unwrap();
    assert_ne!(call(&["context"], &[], 0)["client"], first["client"]);
    assert_eq!(call(&["doctor", "--json"], &[], 0)["reachable"], true);
    drop(fresh);
    let count = calls.lock().unwrap().len();
    let _unrelated = Bridge::start_at(&name, &std::env::current_exe().unwrap(), handler).unwrap();
    assert_eq!(call(&["context"], &[], 6)["code"], "APP_UNAVAILABLE");
    assert_eq!(count, calls.lock().unwrap().len());
}

#[test]
fn cli_and_mcp_real_subprocesses() {
    channel(Path::new(CLI));
    if let Some(path) = std::env::var_os("SCIDRAW_TEST_LEGACY_CLI") {
        channel(Path::new(&path));
    }
}

#[test]
fn legacy_instance_keeps_its_isolation_and_new_variable_takes_priority() {
    let name = instance();
    let _bridge =
        Bridge::start_at(&name, Path::new(CLI), |_, _, _| json!({"status":"ok"})).unwrap();
    let mut doctor = Command::new(CLI);
    doctor
        .args(["doctor", "--json"])
        .env_remove("SCIDRAW_BRIDGE_INSTANCE")
        .env("SFIG_BRIDGE_INSTANCE", &name);
    let reachable =
        |cmd: &mut Command| parse(&cmd.output().unwrap().stdout).unwrap()["reachable"] == true;
    assert!(reachable(&mut doctor));
    assert!(!reachable(
        doctor.env("SCIDRAW_BRIDGE_INSTANCE", instance())
    ));
    assert!(!reachable(doctor.env("SCIDRAW_BRIDGE_INSTANCE", "../")));
}

#[test]
fn discovery_and_invalid_inputs_are_offline() {
    let name = instance();
    assert_eq!(
        cli(&name, &["help", "--json"], &[], 0)["tools"],
        json!(tools())
    );
    assert_eq!(
        cli(&name, &["schema", "change", "--json"], &[], 0),
        parse(include_bytes!(
            "../../../packages/contracts/change.schema.json"
        ))
        .unwrap()
    );
    for argv in [
        &["context", "--document", "a", "--document", "b"][..],
        &["changes", "--since", "-1"],
        &["changes", "--since", "1.3"],
        &["doctor", "--profile", "p"],
        &["check", "--ids", "n1,n2"],
        &["unknown"],
    ] {
        assert_eq!(cli(&name, argv, &[], 2)["code"], "INVALID_REQUEST");
    }
    let data = br#"{"documentId":"a","\u0064ocumentId":"b"}"#;
    assert_eq!(
        cli(&name, &["context", "--stdin"], data, 2)["code"],
        "INVALID_REQUEST"
    );
}

#[test]
fn mcp_protocol_errors_and_oversize_recovery() {
    let name = instance();
    let input = format!(
        "{}\n{}",
        "a".repeat(1_048_576 + 16385),
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}
{"jsonrpc":"2.0","id":1,"id":2,"method":"ping"}
{"jsonrpc":"2.0","id":true,"method":"ping"}
{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}
{"jsonrpc":"2.0","id":3,"method":"tools/list"}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"scidraw_doctor"}}
{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"scidraw_changes","arguments":{"since":-1}}}
{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"sfig_doctor"}}
{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"sfig_changes","arguments":{"since":-1}}}
{"jsonrpc":"2.0","id":"final","method":"ping"}"#
    );
    let replies = stdio(&name, input.as_bytes());
    assert_eq!(replies.len(), 11);
    for (index, code) in [
        (0, -32600),
        (1, -32002),
        (2, -32700),
        (3, -32600),
        (5, -32002),
        (6, -32602),
        (8, -32602),
    ] {
        assert_eq!(replies[index]["error"]["code"], code);
    }
    assert_eq!(
        replies[7]["result"]["structuredContent"]["code"],
        "INVALID_REQUEST"
    );
    assert_eq!(replies[9]["result"], replies[7]["result"]);
    assert_eq!(replies[10]["id"], "final");
    assert_eq!(replies[10]["result"], json!({}));
}

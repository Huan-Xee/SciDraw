//! Exercise the actual installed command path and two independent stdio
//! processes on a disposable namespace, never a running workbench.
#![cfg(any(target_os = "macos", windows))]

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

// The release CLI only accepts a desktop host installed alongside it. Run
// the two positive integration tests in their own disposable portable layout.
// Keep the regular debug harness path and the production identity checks.
fn test_cli(test: &str) -> Option<std::path::PathBuf> {
    #[cfg(all(windows, not(debug_assertions)))]
    {
        use std::fs;
        let harness = std::env::current_exe().unwrap();
        if harness.file_name().unwrap() == "SciDraw.exe" {
            return Some(scidraw_bridge::cli_path().unwrap());
        }
        let root = Path::new(CLI).parent().unwrap().join(instance());
        fs::create_dir(&root).unwrap();
        let bin = root.join("bin");
        fs::create_dir(&bin).unwrap();
        let app = root.join("SciDraw.exe");
        let cli = bin.join("scidraw.exe");
        fs::copy(harness, &app).unwrap();
        fs::copy(CLI, &cli).unwrap();
        let result = Command::new(&app).args(["--exact", test]).output();
        fs::remove_file(cli).unwrap();
        fs::remove_file(app).unwrap();
        fs::remove_dir(bin).unwrap();
        fs::remove_dir(root).unwrap();
        let result = result.unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        assert!(
            result.status.success() && stdout.contains("1 passed"),
            "{stdout}\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
        None
    }
    #[cfg(not(all(windows, not(debug_assertions))))]
    {
        let _ = test;
        Some(CLI.into())
    }
}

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
        .env("SCIDRAW_LANG", "zh-CN")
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

fn stdio(bin: &Path, endpoint: &str, input: &[u8]) -> Vec<Value> {
    launch(bin, endpoint, &["mcp", "--stdio"], input, 0)
        .split(|b| *b == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| parse(line).unwrap())
        .collect()
}

fn mcp_session(bin: &Path, endpoint: &str, prefix: &str) -> Value {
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
    let replies = stdio(bin, endpoint, input.as_bytes());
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

#[test]
fn cli_and_mcp_real_subprocesses() {
    let Some(exe) = test_cli("cli_and_mcp_real_subprocesses") else {
        return;
    };
    let bin = exe.as_path();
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
    // Discovery must not request pairing, even with an active workspace.
    let help = call(&["help", "--json"], &[], 0);
    let discovery = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":PROTOCOL_VERSION}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
    ].map(|v| v.to_string()).join("\n");
    let replies = stdio(bin, &name, discovery.as_bytes());
    assert_eq!(replies[0]["result"]["instructions"], help["instructions"]);
    assert_eq!(replies[1]["result"]["tools"], help["tools"]);
    assert!(calls.lock().unwrap().is_empty());
    let first = call(&["context", "--json"], &[], 0);
    assert!(first["client"].as_str().unwrap().starts_with("CLI-"));
    let next = call(&["change", "--stdin", "--json"], SAMPLE, 0);
    assert_eq!(next["client"], first["client"]);
    assert_eq!(next["args"], parse(SAMPLE).unwrap());
    let rejected = call(&["changes", "--document", "doc-7", "--since", "41"], &[], 4);
    assert_eq!(rejected["code"], "REVISION_CONFLICT");

    let first_mcp = mcp_session(bin, &name, "scidraw_");
    let other_mcp = mcp_session(bin, &name, "scidraw_");
    assert_ne!(first_mcp, other_mcp);
    assert_ne!(first_mcp, mcp_session(bin, &name, "sfig_"));
    assert_eq!(
        *calls.lock().unwrap(),
        ["context", "change", "changes"].repeat(4)
    );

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
fn legacy_instance_keeps_its_isolation_and_new_variable_takes_priority() {
    let Some(bin) = test_cli("legacy_instance_keeps_its_isolation_and_new_variable_takes_priority")
    else {
        return;
    };
    let name = instance();
    let _bridge = Bridge::start_at(&name, &bin, |_, _, _| json!({"status":"ok"})).unwrap();
    let mut doctor = Command::new(bin);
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

#[cfg(windows)]
#[test]
fn unrelated_host_is_rejected_before_dispatch() {
    let name = format!("other-{}", instance());
    let calls = Arc::new(AtomicU32::new(0));
    let observed = calls.clone();
    let _bridge = Bridge::start_at(&name, Path::new(CLI), move |_, _, _| {
        observed.fetch_add(1, Ordering::Relaxed);
        json!({"status":"ok"})
    })
    .unwrap();
    let reply = cli(&name, &["doctor", "--json"], &[], 6);
    assert_eq!(reply["code"], "APP_UNAVAILABLE");
    assert_eq!(calls.load(Ordering::Relaxed), 0);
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
    let replies = stdio(Path::new(CLI), &name, input.as_bytes());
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

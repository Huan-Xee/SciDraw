//! Exercise the bundled CLI and MCP catalogs without touching a live bridge.
use scidraw_bridge::contract::{tools, PROTOCOL_VERSION};
use serde_json::{json, Value};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn run(args: &[&str], input: &str, status: i32) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_scidraw"))
        .args(args)
        .env("SCIDRAW_LANG", "zh_TW.UTF-8")
        .env("LC_ALL", "fr_FR.UTF-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(status), "{args:?}");
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}
fn assert_text(lang: &str, value: &Value) {
    let text = value.as_str().unwrap();
    assert!(!text.is_empty() && !text.contains("{0}"), "{lang}: {text}");
    if matches!(lang, "en" | "de" | "fr" | "es") {
        assert!(
            !text.chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c)),
            "{lang}: {text}"
        );
    }
}

#[test]
fn seven_languages_keep_cli_and_mcp_schemas_identical() {
    let messages=[
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":PROTOCOL_VERSION}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"scidraw_changes","arguments":{"since":-1}}}),
        json!({"jsonrpc":"2.0","id":4,"method":"scidraw_unknown"}),
    ].map(|s|s.to_string()).join("\n");
    for (lang, success) in [
        ("en", "Success"),
        ("zh-CN", "成功"),
        ("zh-Hant", "成功"),
        ("ja", "成功"),
        ("fr", "Succès"),
        ("de", "Erfolg"),
        ("es", "Éxito"),
    ] {
        let help = &run(&["help", "--lang", lang, "--json"], "", 0)[0];
        assert_eq!(help["language"], lang);
        assert_eq!(help["exitCodes"]["0"], success);
        assert_eq!(help["tools"].as_array().unwrap().len(), 13);
        for (spec, item) in tools().iter().zip(help["tools"].as_array().unwrap()) {
            assert_eq!(item["name"], spec["name"]);
            assert_eq!(item["inputSchema"], spec["inputSchema"]);
            assert_text(lang, &item["description"]);
            if matches!(lang, "zh-CN" | "en")
                && matches!(
                    item["name"].as_str(),
                    Some("scidraw_context" | "scidraw_create" | "scidraw_change")
                )
            {
                let keyword = if lang == "zh-CN" {
                    "结构草图"
                } else {
                    "sketch"
                };
                assert!(item["description"]
                    .as_str()
                    .unwrap()
                    .to_lowercase()
                    .contains(keyword));
            }
            if lang != "zh-CN" {
                assert_ne!(
                    item["description"], spec["description"],
                    "{lang} {}",
                    item["name"]
                );
            }
        }
        for text in help["exitCodes"].as_object().unwrap().values() {
            assert_text(lang, text);
        }
        let bad = &run(&["export", "--stdin", "--lang", lang, "--json"], "{}", 2)[0];
        assert_eq!(bad["code"], "INVALID_REQUEST");
        assert_text(lang, &bad["message"]);
        assert!(bad["message"]
            .as_str()
            .unwrap()
            .contains("arguments.documentId"));
        let replies = run(&["mcp", "--stdio", "--lang", lang], &messages, 0);
        assert_eq!(replies.len(), 4);
        assert_eq!(replies[3]["error"]["code"], -32601);
        assert_text(lang, &replies[3]["error"]["message"]);
        if lang == "en" {
            assert_eq!(replies[3]["error"]["message"], "Method not found");
        }
        assert_text(lang, &replies[0]["result"]["instructions"]);
        let guide = if lang == "zh-CN" {
            include_str!("../../desktop/src/editor/drawing-guide.zh-CN.txt")
        } else {
            include_str!("../../desktop/src/editor/drawing-guide.en.txt")
        };
        assert_eq!(help["instructions"], guide.trim());
        assert_eq!(replies[0]["result"]["instructions"], help["instructions"]);
        assert_eq!(replies[1]["result"]["tools"], help["tools"]);
        let result = &replies[2]["result"];
        assert_eq!(result["isError"], true);
        let bad = &result["structuredContent"];
        assert_eq!(bad["code"], "INVALID_REQUEST");
        assert_text(lang, &bad["message"]);
        assert!(bad["message"].as_str().unwrap().contains("arguments.since"));
        assert_eq!(
            serde_json::from_str::<Value>(result["content"][0]["text"].as_str().unwrap()).unwrap(),
            *bad
        );
    }
}

#[test]
fn language_precedence_and_invalid_flags() {
    assert_eq!(run(&["help"], "", 0)[0]["language"], "zh-Hant");
    for (tag, code) in [
        ("zh-Hans-CN", "zh-CN"),
        ("zh_HK", "zh-Hant"),
        ("fr_CA.UTF-8", "fr"),
        ("en-GB", "en"),
    ] {
        assert_eq!(run(&["--lang", tag, "help"], "", 0)[0]["language"], code);
    }
    for flags in [
        &["help", "--lang", "xx"][..],
        &["help", "--lang"],
        &["help", "--lang", "de", "--lang", "es"],
    ] {
        assert_eq!(run(flags, "", 2)[0]["code"], "INVALID_REQUEST");
    }
}

//! One executable for the command line and the long-lived MCP stdio adapter.
mod mcp;

use scidraw_bridge::contract::{parse, reject, schema, tools, LIMIT, PROTOCOL_VERSION};
use serde_json::{json, Value};
use std::io::{self, Read, Write};
use std::process::ExitCode;

fn exit_code(reply: &Value) -> u8 {
    match reply["status"].as_str() {
        Some("pending") => return 3,
        Some("rejected" | "error" | "failed") => {}
        _ => return 0,
    }
    match reply["code"].as_str().unwrap_or_default() {
        "INVALID_TOOL" | "INVALID_REQUEST" | "INVALID_INPUT" | "INVALID_PARAMS" | "BAD_REQUEST"
        | "SCHEMA_ERROR" => 2,
        "AUTH_REQUIRED"
        | "SCOPE_DENIED"
        | "PERMISSION_DENIED"
        | "AUTH_DENIED"
        | "SESSION_EXPIRED"
        | "ACCESS_DENIED"
        | "PAIRING_REQUIRED"
        | "NOT_AUTHORIZED"
        | "PERMISSION_REQUIRED"
        | "SESSION_REVOKED" => 3,
        "REVISION_CONFLICT" | "SELECTION_CHANGED" | "REQUEST_ID_REUSED" | "RESYNC_REQUIRED"
        | "DOCUMENT_CHANGED" | "OBJECT_BUSY" | "STALE_PREVIEW" => 4,
        "APP_UNAVAILABLE" | "BRIDGE_UNAVAILABLE" => 6,
        "EXPORT_EXISTS" | "SAVE_FAILED" | "EXPORT_FAILED" | "IO_ERROR" | "FILE_ERROR" => 7,
        _ => 5,
    }
}

fn help() -> Value {
    json!({
        "apiVersion":1, "protocolVersion":PROTOCOL_VERSION,
        "usage":"scidraw <command> [--stdin | --key value ...] --json",
        "local":["help","schema <command>","doctor","mcp --stdio"],
        "tools":tools(),
        "examples":{
            "context":"scidraw context --json",
            "catalog":"scidraw catalog --query 采样 --json",
            "change":"scidraw change --stdin --json < change.json",
            "changes":"scidraw changes --document doc-7 --since 41 --json",
            "result":"scidraw result --request-id req-041-a --json",
            "mcp":"scidraw mcp --stdio"
        },
        "exitCodes":{"0":"成功","2":"输入错误","3":"需要授权或等待确认","4":"版本冲突","5":"校验失败","6":"服务不可用","7":"文件失败"},
        "errors":["INVALID_REQUEST","APP_UNAVAILABLE","SCOPE_DENIED","SELECTION_CHANGED","REVISION_CONFLICT",
                  "PARAM_RANGE","LAYOUT_BLOCKED","PLUGIN_MISSING","RESYNC_REQUIRED","REQUEST_ID_REUSED","OBJECT_BUSY"]
    })
}

fn invalid() -> Value {
    reject(
        "INVALID_REQUEST",
        "参数格式有误。请查看 scidraw help --json 或 scidraw schema <命令> --json。",
    )
}

fn flags(tokens: &[&str]) -> Option<Value> {
    let mut args = json!({});
    let (pairs, remainder) = tokens.as_chunks::<2>();
    if !remainder.is_empty() {
        return None;
    }
    for pair in pairs {
        let key = match pair[0] {
            "--document" => "documentId",
            "--query" => "query",
            "--since" => "since",
            "--revision" => "revision",
            "--profile" => "profile",
            "--ids" => "ids",
            "--offset" => "offset",
            "--limit" => "limit",
            "--request-id" => "requestId",
            "--transaction-id" => "transactionId",
            "--base-revision" => "baseRevision",
            "--selection-version" => "selectionVersion",
            _ => return None,
        };
        if args.get(key).is_some() {
            return None;
        }
        args[key] = match key {
            "since" | "revision" | "baseRevision" | "selectionVersion" | "offset" | "limit" => {
                pair[1].parse::<u64>().ok()?.into()
            }
            "ids" => json!(pair[1].split(',').collect::<Vec<_>>()),
            _ => pair[1].into(),
        }
    }
    Some(args)
}

fn run(argv: &[String], input: impl Read) -> Value {
    let tokens: Vec<_> = argv
        .iter()
        .map(String::as_str)
        .filter(|s| *s != "--json")
        .collect();
    let (tool, rest) = match tokens.as_slice() {
        [] | ["help" | "--help" | "-h", ..] => return help(),
        ["schema", name] => return schema(name).cloned().unwrap_or_else(invalid),
        [tool, rest @ ..] if schema(tool).is_some() => (*tool, rest),
        _ => return invalid(),
    };
    let args = if rest == ["--stdin"] {
        let mut bytes = vec![];
        if input
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut bytes)
            .is_err()
        {
            return invalid();
        }
        if bytes.len() > LIMIT {
            return reject("INVALID_REQUEST", "请求超过 1 MiB。");
        }
        let Some(args) = parse(&bytes) else {
            return reject(
                "INVALID_REQUEST",
                "请提供一个没有重复键的 UTF-8 JSON 对象。",
            );
        };
        args
    } else {
        let Some(args) = flags(rest) else {
            return invalid();
        };
        args
    };
    let mut reply = scidraw_bridge::call(tool, args, false);
    if tool == "doctor" {
        reply["executable"] = std::env::current_exe()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
            .into();
        reply["apiVersion"] = 1.into();
        reply["protocolVersion"] = PROTOCOL_VERSION.into();
        reply["reachable"] = (reply["code"] != "APP_UNAVAILABLE").into();
    }
    reply
}

fn main() -> io::Result<ExitCode> {
    let args: Result<Vec<_>, _> = std::env::args_os()
        .skip(1)
        .map(|s| s.into_string())
        .collect();
    let mut out = io::stdout().lock();
    let mut pretty = false;
    let reply = if let Ok(args) = args {
        if args == ["mcp", "--stdio"] {
            mcp::serve(io::stdin().lock(), out)?;
            return Ok(ExitCode::SUCCESS);
        }
        pretty = args.first().is_some_and(|arg| arg == "schema");
        run(&args, io::stdin().lock())
    } else {
        invalid()
    };
    if pretty {
        writeln!(out, "{reply:#}")?;
    } else {
        writeln!(out, "{reply}")?;
    }
    Ok(ExitCode::from(exit_code(&reply)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_flags_preserve_types_and_names() {
        assert_eq!(
            flags(&["--document", "doc-7", "--ids", "a,b", "--revision", "41"]).unwrap(),
            json!({"documentId":"doc-7","ids":["a","b"],"revision":41})
        );
        assert_eq!(
            flags(&[
                "--document",
                "doc-7",
                "--transaction-id",
                "tx",
                "--base-revision",
                "42",
                "--selection-version",
                "8"
            ])
            .unwrap(),
            json!({"documentId":"doc-7","transactionId":"tx","baseRevision":42,"selectionVersion":8})
        );
    }

    #[test]
    fn status_and_exit_codes_match_protocol() {
        assert_eq!(exit_code(&json!({"status":"committed"})), 0);
        assert_eq!(exit_code(&json!({"status":"pending","committed":false})), 3);
        for (code, expected) in [
            ("INVALID_INPUT", 2),
            ("PAIRING_REQUIRED", 3),
            ("SELECTION_CHANGED", 4),
            ("PARAM_RANGE", 5),
            ("APP_UNAVAILABLE", 6),
            ("EXPORT_FAILED", 7),
        ] {
            assert_eq!(exit_code(&reject(code, "")), expected);
        }
    }
}

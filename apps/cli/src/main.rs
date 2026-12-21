//! One executable for the command line and the long-lived MCP stdio adapter.
mod locale;
mod mcp;
use locale::Locale;

use scidraw_bridge::contract::{parse, reject, schema, LIMIT, PROTOCOL_VERSION};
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
        "FILE_CONFLICT" | "EXPORT_EXISTS" | "SAVE_FAILED" | "EXPORT_FAILED" | "IO_ERROR"
        | "FILE_ERROR" => 7,
        _ => 5,
    }
}

fn help(lang: &Locale) -> Value {
    let mut out = json!({
        "version":env!("CARGO_PKG_VERSION"),"language":lang.code,"languages":locale::IDS,
        "apiVersion":1, "protocolVersion":PROTOCOL_VERSION,
        "usage":"scidraw <command> [--lang en] [--stdin | --key value ...] --json",
        "local":["help","schema <command>","doctor","mcp --stdio"],
        "instructions":lang.drawing_guide(),
        "tools":lang.tools(),
        "examples":{
            "context":"scidraw context --json",
            "catalog":lang.tr("scidraw catalog --query 采样 --json"),
            "create":"scidraw create --stdin --json < draft.json",
            "preview":"scidraw preview --document doc-7 --revision 41 --selection-version 2 --format png --json",
            "save":"scidraw save --document doc-7 --revision 41 --selection-version 2 --request-id save-1 --json",
            "export":"scidraw export --stdin --json < export.json",
            "change":"scidraw change --stdin --json < change.json",
            "changes":"scidraw changes --document doc-7 --since 41 --json",
            "result":"scidraw result --request-id req-041-a --json",
            "mcp":"scidraw mcp --stdio"
        },
        "exitCodes":{"0":"成功","2":"输入错误","3":"需要授权或等待确认","4":"版本冲突","5":"校验失败","6":"服务不可用","7":"文件失败"},
        "errors":["INVALID_REQUEST","APP_UNAVAILABLE","SCOPE_DENIED","SELECTION_CHANGED","REVISION_CONFLICT",
                  "PARAM_RANGE","LAYOUT_BLOCKED","PLUGIN_MISSING","RESYNC_REQUIRED","REQUEST_ID_REUSED","OBJECT_BUSY","UNSAVED_CHANGES",
                  "STALE_PREVIEW","PREVIEW_LIMIT","PREVIEW_FAILED","FILE_CONFLICT","SAVE_FAILED","EXPORT_EXISTS","EXPORT_FAILED"]
    });
    for value in out["exitCodes"].as_object_mut().unwrap().values_mut() {
        *value = lang.tr(value.as_str().unwrap()).into();
    }
    out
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
            "--file-name" => "fileName",
            "--directory-handle" => "directoryHandle",
            "--format" => "format",
            "--title" => "title",
            "--width-mm" => "widthMm",
            "--height-mm" => "heightMm",
            "--template-type" => "templateType",
            "--proposal-id" => "proposalId",
            "--ppi" => "ppi",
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
            "widthMm" | "heightMm" => {
                serde_json::Number::from_f64(pair[1].parse::<f64>().ok()?)?.into()
            }
            "ppi" | "since" | "revision" | "baseRevision" | "selectionVersion" | "offset"
            | "limit" => pair[1].parse::<u64>().ok()?.into(),
            "ids" => json!(pair[1].split(',').collect::<Vec<_>>()),
            _ => pair[1].into(),
        }
    }
    Some(args)
}

fn invoke(lang: &Locale, tool: &str, args: Value, mcp: bool) -> Value {
    let fallback = (tool == "catalog")
        .then(|| lang.fallback_query(&args))
        .flatten();
    let mut result = scidraw_bridge::call(tool, args, mcp);
    if let Some(more) = fallback.filter(|_| result["items"].as_array().is_some_and(Vec::is_empty)) {
        result = scidraw_bridge::call(tool, more, mcp);
    }
    if mcp {
        lang.result(&mut result);
    }
    result
}

fn run(lang: &Locale, argv: &[String], input: impl Read) -> Value {
    let tokens: Vec<_> = argv
        .iter()
        .map(String::as_str)
        .filter(|s| *s != "--json")
        .collect();
    let (tool, rest) = match tokens.as_slice() {
        [] | ["help" | "--help" | "-h", ..] => return help(lang),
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
    let mut reply = invoke(lang, tool, args, false);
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
    let mut language = locale::from_environment();
    let mut args = args.ok();
    if let Some(tokens) = &mut args {
        if let Some(at) = tokens.iter().position(|s| s == "--lang") {
            let Some(code) = tokens
                .get(at + 1)
                .and_then(|x| locale::detect(x))
                .filter(|_| tokens.iter().filter(|s| *s == "--lang").count() == 1)
            else {
                let msg = Locale::new(language);
                writeln!(
                    out,
                    "{}",
                    reject(
                        "INVALID_REQUEST",
                        msg.tr("未知的语言选项。请使用 zh-CN、zh-Hant、en、fr、ja、de 或 es。")
                    )
                )?;
                return Ok(ExitCode::from(2));
            };
            language = code;
            tokens.drain(at..at + 2);
        }
    }
    let lang = Locale::new(language);
    let mut reply = if let Some(args) = args {
        if args == ["mcp", "--stdio"] {
            mcp::serve(io::stdin().lock(), out, &lang)?;
            return Ok(ExitCode::SUCCESS);
        }
        pretty = args.first().is_some_and(|arg| arg == "schema");
        run(&lang, &args, io::stdin().lock())
    } else {
        invalid()
    };
    // Include local syntax errors. Never translate an already localized response twice.
    lang.result(&mut reply);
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

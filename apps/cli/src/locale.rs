//! Localize presentation fields only. IDs, protocol names, user-provided
//! strings, file names and artwork must round-trip byte-for-byte.
use scidraw_bridge::contract::tools;
use serde_json::{json, Value};
use std::{collections::BTreeMap, env, sync::LazyLock};

pub const IDS: [&str; 7] = ["zh-CN", "zh-Hant", "en", "fr", "ja", "de", "es"];
pub struct Locale {
    pub code: &'static str,
    strings: BTreeMap<String, String>,
}

static PATTERNS: LazyLock<Vec<String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../desktop/src/host-templates.json")).unwrap()
});
static LABELS: LazyLock<Vec<String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/label-keys.json"))).unwrap()
});

pub fn detect(raw: &str) -> Option<&'static str> {
    let lower = raw.split(['.', '@']).next()?.to_ascii_lowercase();
    let mut parts = lower.split(['-', '_']);
    match parts.next()? {
        "zh" => {
            let suffix: Vec<_> = parts.collect();
            Some(
                if !suffix.contains(&"hans")
                    && suffix
                        .iter()
                        .any(|x| matches!(*x, "hant" | "tw" | "hk" | "mo"))
                {
                    "zh-Hant"
                } else {
                    "zh-CN"
                },
            )
        }
        code => IDS.into_iter().find(|id| *id == code),
    }
}

pub fn from_environment() -> &'static str {
    ["SCIDRAW_LANG", "LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|key| env::var(key).ok())
        .find(|s| !s.is_empty())
        .as_deref()
        .and_then(detect)
        .unwrap_or("en")
}

impl Locale {
    pub fn new(code: &'static str) -> Self {
        macro_rules! bundle {
            ($id:literal) => {
                include_bytes!(concat!(env!("OUT_DIR"), "/", $id, ".deflate"))
            };
        }
        let data: &[u8] = match code {
            "zh-CN" => {
                return Self {
                    code,
                    strings: BTreeMap::new(),
                }
            }
            "zh-Hant" => bundle!("zh-Hant"),
            "fr" => bundle!("fr"),
            "ja" => bundle!("ja"),
            "de" => bundle!("de"),
            "es" => bundle!("es"),
            _ => bundle!("en"),
        };
        let bytes = miniz_oxide::inflate::decompress_to_vec_with_limit(data, 2 * 1024 * 1024)
            .expect("invalid bundled locale");
        let strings = serde_json::from_slice(&bytes).expect("invalid CLI catalog");
        Self { code, strings }
    }
    pub fn tr<'a>(&'a self, key: &'a str) -> &'a str {
        self.strings.get(key).map_or(key, String::as_str)
    }
    // The desktop can copy the same instructions without starting the bridge.
    pub fn drawing_guide(&self) -> &'static str {
        match self.code {
            "zh-CN" => include_str!("../../desktop/src/editor/drawing-guide.zh-CN.txt"),
            _ => include_str!("../../desktop/src/editor/drawing-guide.en.txt"),
        }
        .trim()
    }
    pub fn tools(&self) -> Value {
        let mut rows = tools().to_vec();
        for row in &mut rows {
            // Translate each independent paragraph, keeping legacy descriptions.
            let description = row["description"]
                .as_str()
                .unwrap()
                .lines()
                .map(|line| self.tr(line))
                .collect::<Vec<_>>()
                .join("\n");
            row["description"] = json!(description);
        }
        Value::Array(rows)
    }
    fn diagnostic(&self, source: &str, depth: u8) -> Option<String> {
        if self.code == "zh-CN"
            || !source
                .chars()
                .any(|c| ('\u{3400}'..='\u{9fff}').contains(&c))
        {
            return Some(source.to_string());
        }
        if let Some(known) = self.strings.get(source) {
            return Some(known.clone());
        }
        for key in PATTERNS.iter().map(String::as_str) {
            let Some(mut args) = capture(key, source) else {
                continue;
            };
            if depth < 3
                && matches!(
                    key,
                    "图形校验失败。{0}"
                        | "未提交本次编辑，已保留原图。{0}"
                        | "选区模板校验失败。{0}"
                )
            {
                args[0] = self.diagnostic(&args[0], depth + 1)?;
            }
            if matches!(
                key,
                "{0}请输入 {1} 至 {2} 的整数" | "{0}的实际分辨率低于设定值" | "{0}图形"
            ) {
                args[0] = self.tr(&args[0]).to_owned();
            }
            return Some(substitute(self.tr(key), &args));
        }
        None
    }
    pub fn result(&self, reply: &mut Value) {
        if self.code == "zh-CN" {
            return;
        }
        let fields = |item: &mut Value| {
            for (key, source) in [
                ("message", "sourceMessage"),
                ("suggestion", "sourceSuggestion"),
            ] {
                if let Some(raw) = item[key].as_str() {
                    if let Some(translated) = self.diagnostic(raw, 0) {
                        item[key] = translated.into();
                    } else {
                        // Keep new or third-party diagnostics available to a
                        // developer, without changing artwork or identifiers.
                        item[source] = raw.into();
                        item[key] = self.tr("外部工具返回错误，请根据错误码检查请求。").into();
                    }
                }
            }
        };
        fields(reply);
        for k in ["errors", "warnings"] {
            if let Some(issues) = reply
                .get_mut("checks")
                .and_then(|c| c.get_mut(k))
                .and_then(Value::as_array_mut)
            {
                issues.iter_mut().for_each(fields);
            }
        }
        if let Some(items) = reply.get_mut("items").and_then(Value::as_array_mut) {
            for item in items {
                let ty = item["type"].as_str().unwrap_or("");
                if ty.starts_with("core.") && !ty.contains('/') && !ty.starts_with("core.lib-d-") {
                    if let Some(raw) = item["label"].as_str() {
                        item["label"] = self.tr(raw).into();
                    }
                }
            }
        }
    }
    pub fn fallback_query(&self, args: &Value) -> Option<Value> {
        let query = args.get("query")?.as_str()?.trim().to_lowercase();
        if self.code == "zh-CN" || query.is_empty() {
            return None;
        }
        let key = LABELS
            .iter()
            .find(|key| self.tr(key).to_lowercase() == query)?;
        if *key == query {
            return None;
        }
        let mut more = args.clone();
        more["query"] = json!(key);
        Some(more)
    }
}

// Source templates contain sequential numbered slots. Literal matching avoids
// interpreting identifiers or filenames as patterns, even in nested errors.
fn capture(key: &str, text: &str) -> Option<Vec<String>> {
    let (prefix, mut tail) = key.split_once("{0}")?;
    let mut rest = text.strip_prefix(prefix)?;
    let mut args = Vec::new();
    loop {
        let next = format!("{{{}}}", args.len() + 1);
        if let Some((literal, suffix)) = tail.split_once(&next) {
            if literal.is_empty() {
                return None;
            }
            let (value, left) = rest.split_once(literal)?;
            if value.is_empty() {
                return None;
            }
            args.push(value.to_owned());
            rest = left;
            tail = suffix;
        } else {
            let value = rest.strip_suffix(tail)?;
            if value.is_empty() {
                return None;
            }
            args.push(value.to_owned());
            return Some(args);
        }
    }
}
fn substitute(template: &str, args: &[String]) -> String {
    let mut out = String::new();
    let mut input = template;
    while let Some((head, rest)) = input.split_once('{') {
        out.push_str(head);
        if let Some((i, tail)) = rest.split_once('}') {
            if let Some(arg) = i.parse::<usize>().ok().and_then(|n| args.get(n)) {
                out.push_str(arg);
                input = tail;
                continue;
            }
        }
        out.push('{');
        input = rest;
    }
    out.push_str(input);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localize_only_diagnostics_and_builtin_names() {
        let label = "未命名图稿 {0} · 試料";
        for (code, name) in [
            ("en", "Diamond"),
            ("fr", "Losange"),
            ("ja", "ひし形"),
            ("de", "Raute"),
            ("es", "Rombo"),
            ("zh-CN", "菱形"),
            ("zh-Hant", "菱形"),
        ] {
            let lang = Locale::new(code);
            let data = json!({"name":label,"params":{"message":"成功","label":"菱形"}});
            let mut reply = json!({"message":"请核对 arguments.foo 的字段、类型与取值范围。","fileName":label,
                "checks":{"errors":[{"message":"图形校验失败。工作台正忙，请重试。"}]},
                "objects":[data],"items":[{"type":"core.lib-diamond","label":"菱形"},{"type":"user@1/a","label":"菱形"}]});
            lang.result(&mut reply);
            assert_eq!(reply["fileName"], label);
            assert_eq!(reply["objects"][0], data);
            assert_eq!(reply["items"][0]["label"], name);
            assert_eq!(reply["items"][1]["label"], "菱形");
            assert!(reply["message"].as_str().unwrap().contains("arguments.foo"));
            if name != "菱形" {
                assert_eq!(
                    lang.fallback_query(&json!({"query":name,"revision":33})),
                    Some(json!({"query":"菱形","revision":33}))
                );
            }
            assert!(lang.fallback_query(&json!({"query":"未知组件"})).is_none());
            if code == "en" {
                let text = reply["checks"]["errors"][0]["message"].as_str().unwrap();
                assert!(text.contains(lang.tr("工作台正忙，请重试。")), "{text}");
            }
        }
    }

    #[test]
    fn unknown_diagnostics_preserve_source_and_never_expand_user_content() {
        let lang = Locale::new("en");
        let original = "扩展包自定义信息 {0} {1}";
        let mut result = json!({"message":original});
        lang.result(&mut result);
        assert_eq!(result["sourceMessage"], original);
        assert_eq!(
            result["message"],
            lang.tr("外部工具返回错误，请根据错误码检查请求。")
        );
        assert_eq!(
            substitute("({1}) {0}", &[original.to_owned(), "{0}".to_owned()]),
            format!("({{0}}) {original}")
        );
    }
}

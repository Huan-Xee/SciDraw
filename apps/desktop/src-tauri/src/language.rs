//! Native labels share the editor's BCP 47 identifiers. Never translate IPC
//! operation names, project data, or user-supplied text.
use serde::Serialize;
use std::{collections::HashMap, sync::OnceLock};

pub const LANGUAGES: [(&str, &str); 7] = [
    ("zh-CN", "简体中文"),
    ("zh-Hant", "繁體中文"),
    ("en", "English"),
    ("fr", "Français"),
    ("ja", "日本語"),
    ("de", "Deutsch"),
    ("es", "Español"),
];

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct Language(pub &'static str);

impl Language {
    pub fn parse(code: &str) -> Option<Self> {
        LANGUAGES
            .iter()
            .find(|(id, _)| *id == code)
            .map(|&(id, _)| Self(id))
    }

    fn preferred(code: &str) -> Self {
        let tag = code.to_ascii_lowercase();
        let mut parts = tag.split(['-', '_']);
        let first = parts.next().unwrap_or_default();
        if first == "zh" {
            let mut traditional = false;
            for part in parts {
                match part {
                    "hant" => return Self("zh-Hant"),
                    "hans" => return Self("zh-CN"),
                    "hk" | "tw" | "mo" => traditional = true,
                    _ => (),
                }
            }
            return Self(if traditional { "zh-Hant" } else { "zh-CN" });
        }
        Self::parse(first).unwrap_or(Self("en"))
    }

    pub fn system() -> Self {
        #[cfg(windows)]
        {
            Self::preferred(&crate::platform::locale())
        }
        #[cfg(target_os = "macos")]
        objc2::rc::autoreleasepool(|_| {
            objc2_foundation::NSLocale::preferredLanguages()
                .firstObject()
                .map_or(Self("en"), |tag| Self::preferred(&tag.to_string()))
        })
    }

    pub fn labels(self) -> Option<&'static HashMap<String, String>> {
        // Decode only a selected language. Document defaults can safely keep
        // referring to the original table while a new locale is being loaded.
        macro_rules! catalog {
            ($code:literal) => {{
                static STRINGS: OnceLock<HashMap<String, String>> = OnceLock::new();
                Some(STRINGS.get_or_init(|| {
                    serde_json::from_str(include_str!(concat!(
                        env!("OUT_DIR"),
                        "/native-",
                        $code,
                        ".json"
                    )))
                    .expect("invalid native translations")
                }))
            }};
        }
        match self.0 {
            "en" => catalog!("en"),
            "fr" => catalog!("fr"),
            "ja" => catalog!("ja"),
            "de" => catalog!("de"),
            "es" => catalog!("es"),
            "zh-Hant" => catalog!("zh-Hant"),
            _ => None,
        }
    }

    /// Substitute once so file names containing braces stay literal.
    pub fn format(self, source: &str, values: &[&str]) -> String {
        let mut text = self.tr(source);
        let mut out = String::new();
        while let Some((part, rest)) = text.split_once('{') {
            out.push_str(part);
            if let Some((number, tail)) = rest.split_once('}') {
                if let Some(value) = number.parse::<usize>().ok().and_then(|i| values.get(i)) {
                    out.push_str(value);
                    text = tail;
                    continue;
                }
            }
            out.push('{');
            text = rest;
        }
        out.push_str(text);
        out
    }

    pub fn tr(self, source: &str) -> &str {
        self.labels()
            .and_then(|rows| rows.get(source))
            .map_or(source, String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_preserves_template_syntax_in_user_data() {
        assert_eq!(
            Language("en").format("安装「{0}」？", &["{1} 智能对齐", "ignored"]),
            "Install “{1} 智能对齐”?"
        );
    }

    #[test]
    fn supported_locales_and_fallbacks() {
        for (tag, code) in [
            ("zh-Hans-TW", "zh-CN"),
            ("zh_CN", "zh-CN"),
            ("zh", "zh-CN"),
            ("zh-Hant-CN", "zh-Hant"),
            ("zh-TW", "zh-Hant"),
            ("zh-HK", "zh-Hant"),
            ("zh-MO", "zh-Hant"),
            ("es-MX", "es"),
            ("de-AT", "de"),
            ("fr-CA", "fr"),
            ("ja-JP", "ja"),
            ("ko-KR", "en"),
        ] {
            assert_eq!(Language::preferred(tag).0, code);
        }
        for (id, _) in LANGUAGES {
            let lang = Language::parse(id).unwrap();
            assert_eq!(lang.tr("My custom title"), "My custom title");
            if id != "zh-CN" {
                assert_ne!(lang.tr("设置外观…"), "设置外观…");
            }
        }
        assert!(Language::parse("en-US").is_none());
        assert!(Language::parse("../fake").is_none());
    }
}

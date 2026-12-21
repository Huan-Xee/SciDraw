//! Local editor defaults. They never enter a project, an export or a bridge grant.
use crate::Res;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}
impl Appearance {
    pub fn native(self) -> Option<tauri::Theme> {
        match self {
            Self::System => None,
            Self::Light => Some(tauri::Theme::Light),
            Self::Dark => Some(tauri::Theme::Dark),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Startup {
    Sample,
    Blank,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Format {
    Pdf,
    Svg,
    Png,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EditorDefaults {
    pub theme: Appearance,
    quickbar: bool,
    pub shortcuts: BTreeMap<String, String>,
    startup: Startup,
    width_mm: f64,
    height_mm: f64,
    export_format: Format,
    png_ppi: u16,
    text_model: String,
    text_port: u16,
    vision_model: String,
    vision_port: u16,
}

impl Default for EditorDefaults {
    fn default() -> Self {
        Self {
            theme: Appearance::System,
            quickbar: true,
            shortcuts: BTreeMap::new(),
            startup: Startup::Sample,
            width_mm: 156.,
            height_mm: 96.,
            export_format: Format::Pdf,
            png_ppi: 600,
            text_model: "qwen3:8b".into(),
            text_port: 11434,
            vision_model: String::new(),
            vision_port: 11434,
        }
    }
}
/// Both sides use the same command and conflict table. No arbitrary native
/// menu action can be stored in editor preferences.
#[derive(Deserialize)]
struct Bindings {
    defaults: BTreeMap<String, String>,
    reserved: HashSet<String>,
    #[serde(rename = "windowsReserved")]
    windows_reserved: HashSet<String>,
}
fn bindings() -> &'static Bindings {
    static KEYS: OnceLock<Bindings> = OnceLock::new();
    KEYS.get_or_init(|| {
        let mut keys: Bindings = serde_json::from_str(include_str!("../../src/shortcuts.json"))
            .expect("built-in shortcut table");
        if cfg!(windows) {
            keys.reserved.extend(keys.windows_reserved.drain());
        }
        keys
    })
}
fn valid_chord(s: &str) -> bool {
    // On Windows the UI records physical Ctrl as the primary Cmd modifier.
    // Reject a second spelling that could bypass collisions or menu chords.
    if cfg!(windows) && s.contains("Ctrl+") {
        return false;
    }
    let mut key = s;
    for prefix in ["Cmd+", "Ctrl+", "Alt+", "Shift+"] {
        key = key.strip_prefix(prefix).unwrap_or(key);
    }
    matches!(key.as_bytes(), [b'A'..=b'Z' | b'0'..=b'9'])
        || key
            .strip_prefix('F')
            .is_some_and(|n| !n.starts_with('0') && matches!(n.parse::<u8>(), Ok(1..=19)))
}
impl EditorDefaults {
    pub fn startup_size(&self) -> Option<[f64; 2]> {
        (self.startup == Startup::Blank).then_some([self.width_mm, self.height_mm])
    }

    // Recover good fields independently, even if one stored value is corrupt.
    pub fn load(value: &Value) -> Self {
        let mut result = Self::default();
        if let Some(map) = value.as_object() {
            for (key, v) in map {
                if let Ok(next) = result.patched(&json!({key:v})) {
                    result = next
                }
            }
        }
        result
    }

    // Validate a complete patch before changing the in-memory or persistent values.
    pub fn patched(&self, patch: &Value) -> Res<Self> {
        let invalid = "设置无效，已保留原值。";
        let mut merged = json!(self);
        let fields = patch.as_object().filter(|v| !v.is_empty()).ok_or(invalid)?;
        for (key, value) in fields {
            merged[key] = value.clone();
        }
        let mut result: Self = serde_json::from_value(merged).map_err(|_| invalid)?;
        let table = bindings();
        let mut used = HashSet::new();
        if !result
            .shortcuts
            .keys()
            .all(|key| table.defaults.contains_key(key))
        {
            return Err(invalid.into());
        }
        for (name, default) in &table.defaults {
            let chord = result.shortcuts.get(name).unwrap_or(default);
            if !chord.is_empty()
                && (!valid_chord(chord) || table.reserved.contains(chord) || !used.insert(chord))
            {
                return Err(invalid.into());
            }
        }
        if [result.width_mm, result.height_mm].iter().any(|mm| {
            !(10.0..=1000.0).contains(mm) || (mm * 10.0 - (mm * 10.0).round()).abs() > 1e-8
        }) || !matches!(result.png_ppi, 300 | 600)
            || result.text_port == 0
            || result.vision_port == 0
        {
            return Err(invalid.into());
        }
        for name in [&mut result.text_model, &mut result.vision_model] {
            if name.len() > 180
                || name.encode_utf16().count() > 120
                || name.chars().any(char::is_control)
            {
                return Err(invalid.into());
            }
            *name = name.trim().into();
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    fn windows_primary_modifier_cannot_duplicate_reserved_commands() {
        let start = EditorDefaults::default();
        for key in ["Ctrl+S", "Ctrl+U", "Cmd+Ctrl+U", "Cmd+Y", "Alt+F4", "Cmd+G"] {
            assert!(
                start
                    .patched(&json!({"shortcuts":{"sampler":key}}))
                    .is_err(),
                "{key}"
            );
        }
        let saved = start
            .patched(&json!({"shortcuts":{"sampler":"Cmd+Shift+U"}}))
            .unwrap();
        assert_eq!(EditorDefaults::load(&json!(saved)), saved);
    }
    #[test]
    fn shortcuts_validate_against_native_commands_and_remaining_defaults() {
        let start = EditorDefaults::default();
        let duplicate = if cfg!(windows) {
            "Cmd+Shift+D"
        } else {
            "Ctrl+Shift+D"
        };
        let valid = json!({"sampler":"U","duplicate":duplicate,"pointer":"","effects":"V"});
        let custom = start
            .patched(&json!({"quickbar":false,"shortcuts":valid}))
            .unwrap();
        assert!(!custom.quickbar);
        assert_eq!(json!(custom.shortcuts), valid);
        assert_eq!(EditorDefaults::load(&json!(custom)), custom);
        for invalid in [
            json!({"unlistedAction":"U"}),
            json!({"sampler":"V"}),
            json!({"effects":"Cmd+S"}),
            json!({"sampler":"Shift+Ctrl+Y"}),
            json!({"hand":"F20"}),
            json!({"brush":"Ctrl+G"}),
            json!({"sampler":"u"}),
            json!({"shape":"Cmd+Shift+E"}),
            json!({"ellipse":"1+2"}),
            json!({"effects":"Shift+U","sampler":"Shift+U"}),
            json!({"effects":null}),
        ] {
            assert!(custom.patched(&json!({"shortcuts":invalid})).is_err());
            let prefs = EditorDefaults::load(&json!({"quickbar":false,"shortcuts":invalid}));
            assert!(!prefs.quickbar);
            assert!(prefs.shortcuts.is_empty());
        }
        assert_eq!(
            custom
                .patched(&json!({"quickbar":true,"shortcuts":{}}))
                .unwrap(),
            start
        );
    }

    #[test]
    fn editor_defaults_validate_the_whole_patch_and_recover_individual_fields() {
        let before = EditorDefaults::default();
        let mut next = before
            .patched(
                &json!({"theme":"dark","startup":"blank","widthMm":85.5,"heightMm":110,
            "pngPpi":300,"exportFormat":"svg","textModel":"  model/charts:7b  ",
            "visionModel":"视觉模型","textPort":1,"visionPort":65535}),
            )
            .unwrap();
        assert_eq!(next.text_model, "model/charts:7b");
        assert_eq!(next.theme, Appearance::Dark);
        assert_eq!(before.startup_size(), None);
        assert_eq!(next.startup_size(), Some([85.5, 110.]));
        assert_eq!(EditorDefaults::load(&json!(next)), next);
        for wrong in [
            json!({}),
            json!(null),
            json!({"theme":"blue"}),
            json!({"startup":"reopen"}),
            json!({"enabled":true}),
            json!({"widthMm":9.9}),
            json!({"heightMm":1000.1}),
            json!({"heightMm":60.01}),
            json!({"pngPpi":72}),
            json!({"textPort":0}),
            json!({"visionPort":65536}),
            json!({"textModel":"line\nbreak"}),
            json!({"visionModel":"太".repeat(61)}),
            json!({"theme":"light","exportFormat":"eps"}),
            json!({"pngPpi":"300"}),
        ] {
            assert!(next.patched(&wrong).is_err(), "{wrong}");
        }
        let mut damaged = json!(next);
        damaged["pngPpi"] = (-1).into();
        damaged["unknown"] = true.into();
        next.png_ppi = 600;
        assert_eq!(EditorDefaults::load(&damaged), next);
        assert_eq!(EditorDefaults::load(&Value::Null), before);
    }
}

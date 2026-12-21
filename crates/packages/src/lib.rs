//! Data-only SciDraw API 1 packages. Validate the complete archive before a
//! registry write. Renderers receive sanitized geometry, never SVG markup.
mod resources;
mod studio;

pub use studio::create_template;

use resources::{component, illustration, template};
use scidraw_archive::{digest, object, unpack};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

const MAX_RESOURCE: usize = 1_048_576;
const METADATA: &str = concat!(
    "manifest.json 包标识、版本或作者信息无效。当前应用 ",
    env!("CARGO_PKG_VERSION"),
    " 支持 API 1。"
);
const REQUIRED: &str = "需要 manifest.json 和完整的 UTF-8 LICENSE.txt。";

fn fields(value: &Value, allowed: &[&str]) -> bool {
    value
        .as_object()
        .is_some_and(|obj| obj.keys().all(|k| allowed.contains(&k.as_str())))
}

// Foundation's controlCharacters also includes Unicode format controls
// (Cf), e.g. bidi overrides that could disguise a package name.
fn control(ch: char) -> bool {
    ch.is_control()
        || matches!(ch as u32,
        0xad | 0x600..=0x605 | 0x61c | 0x6dd | 0x70f | 0x890..=0x891 | 0x8e2 |
        0x180e | 0x200b..=0x200f | 0x202a..=0x202e | 0x2060..=0x2064 | 0x2066..=0x206f |
        0xfeff | 0xfff9..=0xfffb | 0x110bd | 0x110cd | 0x13430..=0x1343f |
        0x1bca0..=0x1bca3 | 0x1d173..=0x1d17a | 0xe0001 | 0xe0020..=0xe007f)
}

fn label(raw: &Value) -> bool {
    raw.as_str().is_some_and(|s| {
        s.len() <= 512
            && !s.trim().is_empty()
            && s.encode_utf16().count() <= 200
            && !s.chars().any(control)
    })
}

fn identifier(s: &str) -> bool {
    s.len() <= 64
        && s.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && !matches!(s, "constructor" | "prototype")
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_'))
}

fn valid_id(id: &str) -> bool {
    id.len() <= 96 && id.contains('.') && !id.starts_with("core.") && id.split('.').all(identifier)
}

fn version(raw: &str) -> Option<[u32; 3]> {
    let mut parts = raw.split('.');
    let mut result = [0; 3];
    for field in &mut result {
        let s = parts.next()?;
        if s.len() > 9
            || (s.len() > 1 && s.starts_with('0'))
            || !s.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        *field = s.parse().ok()?;
    }
    parts.next().is_none().then_some(result)
}

/// Safe basename for the registry's <id>@<version>.scidrawpack files.
pub fn valid_key(key: &str) -> bool {
    key.split_once('@')
        .is_some_and(|(id, release)| valid_id(id) && version(release).is_some())
}

fn valid_path(path: &str, kind: &str) -> bool {
    let ext = if kind == "illustration" {
        ".svg"
    } else {
        ".json"
    };
    path.strip_suffix(ext)
        .is_some_and(|s| s.split('/').all(identifier))
}

fn metadata(manifest: &Value) -> Result<String, String> {
    let id = manifest["id"].as_str().ok_or(METADATA)?;
    let release = manifest["version"].as_str().ok_or(METADATA)?;
    let min = manifest["minAppVersion"]
        .as_str()
        .and_then(version)
        .ok_or(METADATA)?;
    if !fields(
        manifest,
        &[
            "id",
            "version",
            "apiVersion",
            "minAppVersion",
            "name",
            "author",
            "license",
            "rights",
            "permissions",
            "contributes",
        ],
    ) || !valid_id(id)
        || version(release).is_none()
        || min > version(env!("CARGO_PKG_VERSION")).expect("stable release version")
        || manifest["apiVersion"].as_f64() != Some(1.0)
        || !["name", "author", "license"]
            .iter()
            .all(|k| label(&manifest[*k]))
    {
        return Err(METADATA.into());
    }
    if !manifest["permissions"]
        .as_array()
        .is_some_and(Vec::is_empty)
    {
        return Err("manifest.json 的 permissions 必须为空。".into());
    }
    if manifest["rights"] != json!({"snapshot":true,"shareSnapshot":true,"export":true}) {
        return Err("manifest.json 必须明确允许保存快照、交换快照及导出。".into());
    }
    Ok(format!("{id}@{release}"))
}

fn decode(raw: &[u8], path: &str) -> Result<Value, String> {
    object(raw).map_err(|e| format!("{path} {e}"))
}

/// Resolve all local resource definitions. The host callback must parse SVG
/// against its declared millimetre size and return an array of safe parts.
pub fn inspect(
    data: &[u8],
    svg: impl Fn(&[u8], [f64; 2], &str) -> Result<Value, String>,
) -> Result<Value, String> {
    let files = unpack(data)?;
    let raw = files
        .get("manifest.json")
        .filter(|bytes| bytes.len() <= MAX_RESOURCE)
        .ok_or(REQUIRED)?;
    files
        .get("LICENSE.txt")
        .filter(|bytes| bytes.len() <= 262_144)
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .filter(|text| !text.trim().is_empty() && !text.contains('\0'))
        .ok_or(REQUIRED)?;
    let mut manifest = decode(raw, "manifest.json")?;
    let key = metadata(&manifest)?;
    let design = manifest["minAppVersion"].as_str().and_then(version) >= Some([1, 6, 0]);
    let captions = manifest["minAppVersion"].as_str().and_then(version) >= Some([1, 5, 0]);
    let charts = manifest["minAppVersion"].as_str().and_then(version) >= Some([1, 4, 0]);
    let pen_width = manifest["minAppVersion"].as_str().and_then(version) >= Some([1, 0, 0]);
    let fragments = manifest["minAppVersion"].as_str().and_then(version) >= Some([0, 8, 0]);
    let entries = manifest["contributes"]
        .as_array_mut()
        .filter(|items| (1..=256).contains(&items.len()))
        .ok_or("manifest.json 需要 1 至 256 项资源。")?;
    let mut ids = HashSet::new();
    let mut declared = HashSet::from(["manifest.json".to_owned(), "LICENSE.txt".to_owned()]);
    let mut resources = HashMap::new();
    for (index, entry) in entries.iter_mut().enumerate() {
        let error = || {
            format!(
                "manifest.json 中的第 {} 项资源缺失、重复或字段不符合约定。",
                index + 1
            )
        };
        let name = entry["id"]
            .as_str()
            .filter(|s| identifier(s))
            .ok_or_else(error)?;
        let kind = entry["kind"].as_str().ok_or_else(error)?;
        let path = entry["src"]
            .as_str()
            .filter(|path| valid_path(path, kind))
            .ok_or_else(error)?;
        let bytes = files
            .get(path)
            .filter(|bytes| bytes.len() <= MAX_RESOURCE)
            .ok_or_else(error)?;
        let keys: &[&str] = if kind == "illustration" {
            &["id", "kind", "label", "tags", "src", "sizeMm", "ports"]
        } else {
            &["id", "kind", "label", "tags", "src"]
        };
        if !fields(entry, keys)
            || !ids.insert(name.to_owned())
            || !declared.insert(path.to_owned())
            || !label(&entry["label"])
            || !entry["tags"]
                .as_array()
                .is_some_and(|tags| tags.len() <= 64 && tags.iter().all(label))
        {
            return Err(error());
        }
        let definition = match kind {
            "illustration" => {
                let (resource, parts) = illustration(entry, path, |size| svg(bytes, size, path))?;
                resources.insert(name.to_owned(), resource);
                json!({"parts":parts})
            }
            "component" => {
                let body = decode(bytes, path)?;
                resources.insert(name.to_owned(), component(&body, path)?);
                body
            }
            "template" => decode(bytes, path)?,
            _ => return Err(format!("{path} 资源类型不受支持。")),
        };
        entry["definition"] = definition;
    }
    // No undeclared files. Resolve templates in a second pass so declaration
    // order is immaterial and a template can never recursively reference one.
    if declared.len() != files.len() {
        return Err("包内存在未声明的资源。".into());
    }
    for entry in entries.iter_mut().filter(|e| e["kind"] == "template") {
        if entry["definition"]["format"] == studio::FORMAT {
            if !fragments {
                return Err("可编辑选区模板要求 minAppVersion 至少为 0.8.0。".into());
            }
            if !pen_width && studio::has_pen_width(&entry["definition"]) {
                return Err("自定义线宽模板要求 minAppVersion 至少为 1.0.0。".into());
            }
            if !design && studio::has_design(&entry["definition"]) {
                return Err(
                    "含变换、比例锁或外观效果的模板要求 minAppVersion 至少为 1.6.0。".into(),
                );
            }
            if !captions && studio::has_label_locale(&entry["definition"]) {
                return Err("多语言采样带模板要求 minAppVersion 至少为 1.5.0。".into());
            }
            if !charts && studio::has_chart(&entry["definition"]) {
                return Err("数据图表模板要求 minAppVersion 至少为 1.4.0。".into());
            }
            studio::resolve(&mut entry["definition"])?;
            continue;
        }
        template(
            &entry["definition"],
            entry["src"].as_str().ok_or(METADATA)?,
            &resources,
        )?;
    }
    // Keep package identity stable when ZIP compression or timestamps change.
    // unpack returns a sorted map with the verified checksums file removed.
    let records: String = files
        .iter()
        .map(|(path, bytes)| format!("{}  {path}\n", digest(bytes)))
        .collect();
    manifest["digest"] = digest(records.as_bytes()).into();
    manifest["key"] = key.into();
    Ok(manifest)
}

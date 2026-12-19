use super::MAX_MEMBER;
use serde_json::Value;
use std::collections::HashSet;

const INVALID: &str = "工程文件需要 UTF-8 JSON 对象，请检查语法和嵌套深度。";

/// A normal JSON map silently replaces a repeated field. Inspect key spans
/// before decoding so that the limit applies to the original UTF-8 bytes
/// (including escape sequences) and compare names after unescaping.
pub fn object(data: &[u8]) -> Result<Value, String> {
    if data.len() > MAX_MEMBER || data.contains(&0) {
        return Err(INVALID.into());
    }
    let mut levels = Vec::new();
    let mut fields = 0;
    let mut i = 0;
    while let Some(&byte) = data.get(i) {
        i += 1;
        match byte {
            b'{' | b'[' => {
                if levels.len() >= 20 {
                    return Err(INVALID.into());
                }
                levels.push(HashSet::<String>::new());
            }
            b'}' | b']' => {
                levels.pop().ok_or(INVALID)?;
            }
            b'"' => {
                let start = i - 1;
                loop {
                    let ch = data.get(i).ok_or(INVALID)?;
                    i += 1;
                    match ch {
                        b'\\' => i += 1,
                        b'"' => break,
                        _ => (),
                    }
                }
                let end = i;
                while data.get(i).is_some_and(u8::is_ascii_whitespace) {
                    i += 1;
                }
                if data.get(i) == Some(&b':') {
                    fields += 1;
                    if fields > 200_000 || end - start > 2048 {
                        return Err(INVALID.into());
                    }
                    let key = serde_json::from_slice(&data[start..end]).map_err(|_| INVALID)?;
                    if !levels.last_mut().ok_or(INVALID)?.insert(key) {
                        return Err("工程文件含有重复字段。".into());
                    }
                }
            }
            _ => (),
        }
    }
    let value: Value = serde_json::from_slice(data).map_err(|_| INVALID)?;
    if !levels.is_empty() || !value.is_object() {
        return Err(INVALID.into());
    }
    Ok(value)
}

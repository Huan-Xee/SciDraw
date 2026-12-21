//! Single source for CLI discovery, MCP tool descriptions and host input checks.
//! Resource existence, permissions, busy objects and revisions belong to the
//! document service. The bridge never infers a grant from a valid request.
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{json, Map, Value};
use std::fmt;
use std::sync::LazyLock;

pub const LIMIT: usize = 1_048_576;
pub const PROTOCOL_VERSION: &str = "2025-11-25";

pub fn reject(code: &str, message: &str) -> Value {
    json!({"status":"rejected","code":code,"message":message,"committed":false})
}

pub(crate) fn unavailable() -> Value {
    reject(
        "APP_UNAVAILABLE",
        "无法连接 SciDraw。请检查桌面应用、外部 Agent 开关与随附的 scidraw。",
    )
}

// serde_json::Value normally keeps only the last occurrence of duplicate keys.
// Check decoded keys at every nesting level, including escaped aliases.
#[derive(Clone, Copy)]
struct Strict(u8);

impl Strict {
    fn nested<E: de::Error>(self) -> Result<Self, E> {
        if self.0 >= 64 {
            Err(E::custom("too deeply nested"))
        } else {
            Ok(Self(self.0 + 1))
        }
    }
}

impl<'de> DeserializeSeed<'de> for Strict {
    type Value = Value;
    fn deserialize<D: de::Deserializer<'de>>(self, de: D) -> Result<Value, D::Error> {
        de.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Strict {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value without duplicate keys")
    }
    fn visit_bool<E>(self, v: bool) -> Result<Value, E> {
        Ok(v.into())
    }
    fn visit_i64<E>(self, v: i64) -> Result<Value, E> {
        Ok(v.into())
    }
    fn visit_u64<E>(self, v: u64) -> Result<Value, E> {
        Ok(v.into())
    }
    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Value, E> {
        if v.is_finite() {
            Ok(v.into())
        } else {
            Err(E::custom("non-finite number"))
        }
    }
    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_str<E>(self, v: &str) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Value, M::Error> {
        let nested = self.nested()?;
        let mut object = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if object.contains_key(&key) {
                return Err(de::Error::custom("duplicate key"));
            }
            object.insert(key, map.next_value_seed(nested)?);
        }
        Ok(Value::Object(object))
    }

    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Value, S::Error> {
        let nested = self.nested()?;
        let mut values = vec![];
        while let Some(v) = seq.next_element_seed(nested)? {
            values.push(v);
        }
        Ok(Value::Array(values))
    }
}

pub fn parse(bytes: &[u8]) -> Option<Value> {
    let mut de = serde_json::Deserializer::from_slice(bytes);
    let value = Strict(0).deserialize(&mut de).ok()?;
    de.end().ok()?;
    value.is_object().then_some(value)
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({"type":"object","additionalProperties":false,"properties":properties,"required":required})
}

static DOCTOR: LazyLock<Value> = LazyLock::new(|| object(json!({}), &[]));
static TOOLS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    let text = json!({"type":"string","minLength":1,"maxLength":200});
    let uint = json!({"type":"integer","minimum":0,"maximum":9_007_199_254_740_991u64});
    let read = |mut properties: Value, required: &[&str]| {
        properties["documentId"] = text.clone();
        properties["revision"] = uint.clone();
        object(properties, required)
    };
    let tool = |name: &str, description: &str, input: Value, write: bool| {
        json!({
            "name": format!("scidraw_{name}"), "description":description, "inputSchema":input,
            "outputSchema":{"type":"object","properties":{"status":{"type":"string"},"code":{"type":"string"}}},
            "annotations":{"readOnlyHint":!write,"openWorldHint":false}
        })
    };
    let paged = |mut props: Value| {
        props["offset"] = json!({"type":"integer","minimum":0,"maximum":4000});
        props["limit"] = json!({"type":"integer","minimum":1,"maximum":1000});
        read(props, &[])
    };
    let change = parse(include_bytes!(
        "../../../packages/contracts/change.schema.json"
    ))
    .expect("invalid bundled change.schema.json");
    let request_id = json!({"type":"string","minLength":1,"maxLength":200});
    let handle = json!({"type":"string","minLength":1,"maxLength":128});
    let filename = json!({"type":"string","minLength":1,"maxLength":180});
    let size = json!({"type":"number","minimum":10,"maximum":1000});
    let transfer = |mut props: Value, required: &[&str], write: bool| {
        let mut fields = vec!["documentId", "revision", "selectionVersion"];
        props["selectionVersion"] = uint.clone();
        if write {
            props["requestId"] = request_id.clone();
            fields.push("requestId");
        }
        fields.extend(required);
        read(props, &fields)
    };
    vec![
        tool("context","仅讨论构图且资料足够时，直接在对话中画结构草图，无需配对。\n读取当前授权范围、对象、修订号和选区版本。首次使用须在桌面配对。若 truncated 为真，以 nextOffset 和同一 revision 继续读取。",paged(json!({})),false),
        tool("catalog","按关键词查询可用组件。",read(json!({"query":{"type":"string"}}),&[]),false),
        tool("read","读取授权对象的摘要。可指定 limit、offset；若 truncated 为真，保留相同 ids 与 revision，按 nextOffset 续读。",paged(json!({"ids":{"type":"array","minItems":0,"maxItems":1000,"items":text}})),false),
        tool("changes","读取指定修订之后的变更。",read(json!({"since":uint}),&["since"]),false),
        tool("create","会切换当前文档。只看结构草图时不要调用。\n经单独授权后从空白画板或已安装的模板新建草稿。先保存当前图稿。成功后使用返回的新文档编号重新读取上下文。",
             transfer(json!({"title":{"type":"string","minLength":1,"maxLength":160},"widthMm":size,"heightMm":size,
                 "templateType":{"type":"string","minLength":1,"maxLength":240}}),&[],true),true),
        tool("change","preview 会生成待审批提案。只看结构草图时不要调用。局部修改只改目标。\n一次预览或提交一批操作。先读 context 并沿用 scope。redraw 授权可新增分支、调整尺寸样式和移除选中对象，必须由用户审批。每批使用唯一 requestId，重试保持内容与 ID 不变。最多 200 项、1 MiB。",change,true),
        tool("result","按 requestId 查询本会话的请求结果。",read(json!({"requestId":text}),&["requestId"]),false),
        tool("preview","仅渲染获准对象的 PNG 或 SVG。可用 proposalId 预览本会话待审批的改动。返回图像和毫米坐标，不含实验照片像素。",
             transfer(json!({"proposalId":request_id,"format":{"enum":["png","svg"]},
                 "ids":{"type":"array","minItems":1,"maxItems":4000,"items":text}}),&[],false),false),
        tool("check","检查当前范围内的图形。",read(json!({"profile":text}),&[]),false),
        tool("export","导出当前画板的 PDF、SVG 或 PNG。使用 context 返回的目录句柄和单个文件名，不覆盖已有文件。PNG 可选 300 或 600 ppi。",
             transfer(json!({"directoryHandle":handle,"fileName":filename,"format":{"enum":["pdf","svg","png"]},"ppi":{"type":"integer","enum":[300,600]}}),
               &["directoryHandle","fileName","format"],true),true),
        tool("save","保存当前工程。首次保存使用授权的目录句柄和 .scidraw 文件名。已有绑定时省略这两项。禁止传入路径。",
             transfer(json!({"directoryHandle":handle,"fileName":filename}),&[],true),true),
        tool("undo","只撤销本会话位于栈顶的指定事务。",object(json!({"documentId":text,"transactionId":text,"baseRevision":uint,"selectionVersion":uint}),&["documentId","transactionId","baseRevision","selectionVersion"]),true),
        tool("cancel","取消本会话尚未提交的提案。",object(json!({"documentId":text,"requestId":text}),&["requestId"]),true),
    ]
});

pub fn tools() -> &'static [Value] {
    &TOOLS
}

pub fn schema(tool: &str) -> Option<&'static Value> {
    if tool == "doctor" {
        return Some(&DOCTOR);
    }
    let name = format!("scidraw_{tool}");
    tools()
        .iter()
        .find(|spec| spec["name"] == name)?
        .get("inputSchema")
}

pub fn invalid(tool: &str, args: &Value) -> Option<Value> {
    let Some(spec) = schema(tool) else {
        return Some(reject(
            "INVALID_TOOL",
            "未知命令。用 scidraw help --json 检查支持范围。",
        ));
    };
    if args.to_string().len() > LIMIT {
        return Some(reject("INVALID_REQUEST", "请求过大或包含非法数值。"));
    }
    mismatch(args, spec, "arguments").map(|path| {
        reject(
            "INVALID_REQUEST",
            &format!("请核对 {path} 的字段、类型与取值范围。"),
        )
    })
}

// Covers exactly the subset of JSON Schema used by the bundled tool contracts.
fn mismatch(value: &Value, spec: &Value, path: &str) -> Option<String> {
    for keyword in ["anyOf", "oneOf"] {
        if let Some(options) = spec[keyword].as_array() {
            let matches = options
                .iter()
                .filter(|s| mismatch(value, s, path).is_none())
                .count();
            if matches == 0 || (keyword == "oneOf" && matches != 1) {
                return Some(path.to_owned());
            }
        }
    }

    let n = value.as_f64();
    let numeric = |v: &Value| n.is_some() && n == v.as_f64();
    let typed = match spec["type"].as_str() {
        None => true,
        Some("object") => value.is_object(),
        Some("array") => value.is_array(),
        Some("string") => value.is_string(),
        Some("number") => value.is_number(),
        Some("integer") => n.is_some_and(|v| v.fract() == 0.0),
        Some("boolean") => value.is_boolean(),
        _ => false,
    };
    if !typed
        || spec.get("const").is_some_and(|v| v != value && !numeric(v))
        || spec["enum"]
            .as_array()
            .is_some_and(|set| !set.contains(value))
    {
        return Some(path.to_owned());
    }
    let min = |key: &str| spec[key].as_u64().unwrap_or_default() as usize;
    match value {
        Value::Object(obj) => {
            if obj.len() < min("minProperties") {
                return Some(path.to_owned());
            }
            if let Some(required) = spec["required"].as_array() {
                for key in required.iter().filter_map(Value::as_str) {
                    if !obj.contains_key(key) {
                        return Some(format!("{path}.{key}"));
                    }
                }
            }
            for (key, child) in obj {
                if let Some(sub) = spec["properties"].get(key) {
                    if let Some(error) = mismatch(child, sub, &format!("{path}.{key}")) {
                        return Some(error);
                    }
                } else if spec["additionalProperties"] == false {
                    return Some(format!("{path}.{key}"));
                }
            }
        }
        Value::Array(items) => {
            if items.len() < min("minItems")
                || spec["maxItems"]
                    .as_u64()
                    .is_some_and(|max| items.len() as u64 > max)
            {
                return Some(path.to_owned());
            }
            if let Some(sub) = spec.get("items") {
                for (i, item) in items.iter().enumerate() {
                    if let Some(error) = mismatch(item, sub, &format!("{path}[{i}]")) {
                        return Some(error);
                    }
                }
            }
        }
        Value::String(s)
            if s.chars().count() < min("minLength")
                || spec["maxLength"]
                    .as_u64()
                    .is_some_and(|n| s.chars().count() as u64 > n) =>
        {
            return Some(path.to_owned())
        }
        Value::Number(number) => {
            let x = number.as_f64()?;
            if spec["minimum"].as_f64().is_some_and(|m| x < m)
                || spec["maximum"].as_f64().is_some_and(|m| x > m)
            {
                return Some(path.to_owned());
            }
        }
        _ => {}
    }
    None
}

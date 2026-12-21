//! Read the editable style of an existing object, or stamp just the requested
//! attributes on a selection. Only the active page is in scope. Geometry,
//! source parameters, manual routes and the publication ratio stay untouched.
use super::*;
use scidraw_geometry as g;

const FIELDS: &str = "ink accent fill size weight strokePt radiusMm gradient shadow opacity";

/// A null stroke slot means the width must be measured from the current
/// physical drawing. Reading the pen is necessary only on the source node.
fn slots(obj: &Value) -> Reply<Value> {
    if obj.get("from").is_some() {
        return Ok(json!({"accent":g::INK,"strokePt":null}));
    }
    let fields = match text(&obj["type"]) {
        "core.text" => json!({"ink":g::INK,"size":8,"weight":400}),
        "core.math" => json!({"ink":g::INK,"size":8}),
        "core.block" | "core.operator" => {
            let fill = if obj["type"] == "core.block" {
                "#E6EFFB"
            } else {
                "#ECF5F2"
            };
            json!({"ink":g::INK,"size":8,"weight":500,"fill":fill,"accent":g::BLUE,"strokePt":null})
        }
        "core.strip" => {
            json!({"ink":g::INK,"size":8,"weight":500,"fill":g::PALE,"accent":g::BLUE,"strokePt":null})
        }
        "core.matrix" => json!({"fill":"#F7FAFF","accent":g::BLUE,"strokePt":null}),
        "core.shape" | "core.ellipse" => json!({"fill":"#EDF3FA","accent":g::BLUE,"strokePt":null}),
        "core.chart" => {
            let primary = match text(&obj["params"]["palette"]) {
                "contrast" => "#0072B2",
                "mono" => "#1D2936",
                _ => "#225F9F",
            };
            json!({"ink":g::INK,"accent":primary,"size":8,"strokePt":null})
        }
        "core.photo" => {
            let accent = if obj["params"]["tone"] == "dark" {
                "#121923"
            } else {
                "#FFFFFF"
            };
            let mut fields = json!({"accent":accent,"size":8.5});
            if !obj["params"]["inset"].is_null() || !array(&obj["params"]["marks"]).is_empty() {
                fields["strokePt"] = Value::Null;
            }
            fields
        }
        "core.vector" => {
            let mut roles = json!({});
            if obj["params"]["fill"] == true {
                roles["fill"] = g::PALE.into();
            }
            if obj["params"]["stroke"] == true {
                roles["accent"] = g::INK.into();
                roles["strokePt"] = Value::Null;
            }
            roles
        }
        ty if ty.starts_with("core.lib-") => g::brush_defaults(obj)?,
        _ => return Err(invalid("插件快照没有可复制的样式")),
    };
    Ok(fields)
}

pub(super) fn sample(doc: &Value, key: &str) -> Reply<Value> {
    let obj = all(doc)
        .find(|o| id(o) == key)
        .ok_or_else(|| reject("NOT_FOUND", "找不到样式来源"))?;
    let mut result = slots(obj)?;
    let edge = obj.get("from").is_some();
    let source = if edge { obj } else { &obj["overrides"] };
    for (key, value) in result.as_object_mut().unwrap() {
        let name = if edge && key == "accent" {
            "color"
        } else {
            key.as_str()
        };
        if let Some(v) = source.get(name) {
            *value = v.clone();
        }
    }
    if result.get("strokePt").is_some_and(Value::is_null) {
        let parts = if edge {
            g::edge_parts(doc, obj)?
        } else {
            g::node_parts(obj)?
        };
        let mm = array(&parts)
            .iter()
            .filter_map(|p| p["sw"].as_f64())
            .fold(0., f64::max);
        // Legacy paths may have sub-hairline pens. Do not reinterpret those
        // paths on load. Only newly applied widths have an editable range.
        result["strokePt"] = (mm / g::PT).clamp(0.01, 60.).into();
    }
    for key in g::effects::FIELDS {
        if let Some(v) = source.get(key) {
            result[key] = v.clone();
        }
    }
    Ok(result)
}

pub(super) fn valid_field(key: &str, value: &Value) -> bool {
    match key {
        "ink" | "fill" | "accent" => g::color(value),
        "size" => g::num(value, 3., 96.),
        "weight" => matches!(value.as_u64(), Some(400 | 500 | 600 | 700)),
        "strokePt" => g::stroke_pt(value),
        _ => g::effects::valid(key, value) || value.is_null() && g::effects::FIELDS.contains(&key),
    }
}

pub(super) fn apply(doc: &mut Value, op: &Value) -> Reply<()> {
    keys(op, "op ids style")?;
    let style = &op["style"];
    keys(style, FIELDS)?;
    let attributes = style.as_object().unwrap();
    if attributes.is_empty() || !attributes.iter().all(|(k, v)| valid_field(k, v)) {
        return Err(invalid("请检查样式、颜色、字号与线宽"));
    }
    let list = &op["ids"];
    if !strings(list, 4000) || array(list).is_empty() {
        return Err(invalid("请选择要应用样式的对象"));
    }
    let mut remaining: HashSet<_> = array(list).iter().map(text).collect();
    if remaining.len() != array(list).len() {
        return Err(invalid("样式目标重复"));
    }
    let mut applied = false;
    let mut editable = false;
    for collection in ["nodes", "edges"] {
        let edge = collection == "edges";
        for obj in doc[collection].as_array_mut().unwrap() {
            if !remaining.remove(id(obj)) {
                continue;
            }
            if obj["locked"] == true
                || obj["locks"]["style"] == true
                || obj.get("snapshot").is_some()
            {
                continue;
            }
            editable = true;
            let supported = slots(obj)?;
            for (key, value) in attributes {
                if supported.get(key).is_none() && !g::effects::supports(obj, key)
                    || key == "gradient" && supported.get("fill").is_none()
                {
                    continue;
                }
                if edge {
                    let name = if key == "accent" { "color" } else { key };
                    obj[name] = value.clone();
                } else if value.is_null() {
                    obj["overrides"].as_object_mut().unwrap().remove(key);
                } else {
                    obj["overrides"][key] = value.clone();
                }
                applied = true;
            }
        }
    }
    if !remaining.is_empty() {
        return Err(reject("NOT_FOUND", "样式目标已失效"));
    }
    if !editable {
        return Err(reject("OBJECT_LOCKED", "所选对象的样式已锁定或为只读快照"));
    }
    if !applied {
        return Err(invalid("所选对象不支持这些样式字段"));
    }
    Ok(())
}

use super::{fields, identifier, label};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::ops::RangeInclusive;

pub(super) struct Resource {
    size: [f64; 2],
    ports: HashMap<String, Direction>,
    kind: Kind,
}

enum Kind {
    Illustration(usize),
    Strip {
        count: Parameter,
        highlight: Parameter,
    },
}

enum Direction {
    Input,
    Output,
    Both,
}

struct Parameter {
    range: RangeInclusive<usize>,
    default: usize,
}

fn integer(value: &Value) -> Option<usize> {
    let n = value.as_f64()?;
    ((0.0..=100.0).contains(&n) && n.fract() == 0.0).then_some(n as usize)
}

fn pair(raw: &Value, range: RangeInclusive<f64>) -> Option<[f64; 2]> {
    let [x, y] = raw.as_array()?.as_slice() else {
        return None;
    };
    let values = [x.as_f64()?, y.as_f64()?];
    values.iter().all(|v| range.contains(v)).then_some(values)
}

fn ports(raw: &Value, path: &str) -> Result<HashMap<String, Direction>, String> {
    let entries = raw
        .as_array()
        .filter(|ports| ports.len() <= 32)
        .ok_or_else(|| format!("{path} 的 ports 无效。"))?;
    let mut result = HashMap::new();
    let bad = || format!("{path} 端口名称、方向或坐标无效。");
    for port in entries {
        let id = port["id"]
            .as_str()
            .filter(|s| identifier(s))
            .ok_or_else(bad)?;
        let direction = match port["direction"].as_str() {
            Some("in") => Direction::Input,
            Some("out") => Direction::Output,
            Some("both") => Direction::Both,
            _ => return Err(bad()),
        };
        if !fields(port, &["id", "direction", "at"])
            || pair(&port["at"], 0.0..=1.0).is_none()
            || result.insert(id.to_owned(), direction).is_some()
        {
            return Err(bad());
        }
    }
    Ok(result)
}

pub(super) fn illustration(
    entry: &Value,
    path: &str,
    parse: impl FnOnce([f64; 2]) -> Result<Value, String>,
) -> Result<(Resource, Value), String> {
    let size = pair(&entry["sizeMm"], 0.1..=1000.0).ok_or_else(|| format!("{path} 尺寸错误。"))?;
    let ports = entry
        .get("ports")
        .map(|p| ports(p, path))
        .transpose()?
        .unwrap_or_default();
    let parts = parse(size)?;
    let count = parts
        .as_array()
        .filter(|items| (1..=2000).contains(&items.len()) && items.iter().all(Value::is_object))
        .ok_or_else(|| format!("{path} SVG 图元无效或超过限制。"))?
        .len();
    Ok((
        Resource {
            size,
            ports,
            kind: Kind::Illustration(count),
        },
        parts,
    ))
}

impl Parameter {
    fn read(spec: &Value, name: &str, path: &str) -> Result<Self, String> {
        let bad = || format!("{path} 的参数 {name} 需要合法整数范围和默认值，最多 100 格。");
        let min = integer(&spec["min"]).ok_or_else(bad)?;
        let max = integer(&spec["max"]).ok_or_else(bad)?;
        let default = integer(&spec["default"]).ok_or_else(bad)?;
        let range = min..=max;
        if !fields(spec, &["type", "label", "min", "max", "default"])
            || spec["type"] != "integer"
            || !label(&spec["label"])
            || !range.contains(&default)
            || (name == "count" && min == 0)
        {
            return Err(bad());
        }
        Ok(Self { range, default })
    }

    fn resolve(&self, params: &Value, name: &str, path: &str, id: &str) -> Result<usize, String> {
        let Some(raw) = params.get(name) else {
            return Ok(self.default);
        };
        integer(raw)
            .filter(|n| self.range.contains(n))
            .ok_or_else(|| format!("{path} 的 {id} 节点参数 {name} 无效。"))
    }
}

pub(super) fn component(obj: &Value, path: &str) -> Result<Resource, String> {
    let bad =
        || format!("{path} 需要有效尺寸、count 与 highlight 参数以及 highlight ≤ count 约束。");
    let size = pair(&obj["sizeMm"], 0.1..=1000.0).ok_or_else(bad)?;
    let specs = &obj["parameters"];
    let [rule] = obj["constraints"].as_array().ok_or_else(bad)?.as_slice() else {
        return Err(bad());
    };
    if !fields(
        obj,
        &["sizeMm", "parameters", "constraints", "ports", "recipe"],
    ) || !fields(specs, &["count", "highlight"])
        || !fields(rule, &["op", "left", "right", "message"])
        || rule["op"] != "lte"
        || rule["left"] != "highlight"
        || rule["right"] != "count"
        || !label(&rule["message"])
    {
        return Err(bad());
    }
    let count = Parameter::read(&specs["count"], "count", path)?;
    let highlight = Parameter::read(&specs["highlight"], "highlight", path)?;
    let recipe = &obj["recipe"];
    let valid_gap = recipe["gapRatio"].as_f64().is_some_and(|gap| {
        (0.0..1.0).contains(&gap) && size[0] * (1.0 - gap) / (*count.range.end() as f64) >= 0.0005
    });
    if highlight.default > count.default
        || !valid_gap
        || !fields(
            recipe,
            &[
                "kind",
                "shape",
                "countParam",
                "accentParam",
                "accentEnd",
                "gapRatio",
                "normalRole",
                "accentRole",
            ],
        )
        || recipe["kind"] != "repeatX"
        || recipe["shape"] != "rect"
        || recipe["countParam"] != "count"
        || recipe["accentParam"] != "highlight"
        || !matches!(recipe["accentEnd"].as_str(), Some("left" | "right"))
        || recipe["normalRole"] != "neutral"
        || recipe["accentRole"] != "emphasis"
    {
        return Err(format!("{path} 的默认高亮数或 repeatX 矩形规则不受支持。"));
    }
    Ok(Resource {
        size,
        ports: ports(&obj["ports"], path)?,
        kind: Kind::Strip { count, highlight },
    })
}

fn endpoint(raw: &Value) -> Option<(&str, &str)> {
    let [node, port] = raw.as_array()?.as_slice() else {
        return None;
    };
    Some((node.as_str()?, port.as_str()?))
}

pub(super) fn template(
    obj: &Value,
    path: &str,
    resources: &HashMap<String, Resource>,
) -> Result<(), String> {
    let bad = || format!("{path} 模板画板、节点或连线数量无效。");
    if !fields(obj, &["boardMm", "nodes", "edges"]) {
        return Err(bad());
    }
    let board = pair(&obj["boardMm"], 10.0..=1000.0).ok_or_else(bad)?;
    let nodes = obj["nodes"]
        .as_array()
        .filter(|a| (1..=1000).contains(&a.len()))
        .ok_or_else(bad)?;
    let edges = obj["edges"]
        .as_array()
        .filter(|a| a.len() <= 3000)
        .ok_or_else(bad)?;
    let mut ids = HashSet::new();
    let mut mapping = HashMap::new();
    let mut total = 0;
    for node in nodes {
        let bad = || format!("{path} 含重复节点、无效引用、越界位置或模板递归。");
        let id = node["id"]
            .as_str()
            .filter(|s| identifier(s))
            .ok_or_else(bad)?;
        let resource = node["type"]
            .as_str()
            .and_then(|s| s.strip_prefix("self:"))
            .and_then(|s| resources.get(s))
            .ok_or_else(bad)?;
        let at = pair(&node["atMm"], 0.0..=1000.0).ok_or_else(bad)?;
        if !fields(node, &["id", "type", "atMm", "params"])
            || !ids.insert(id)
            || at[0] + resource.size[0] > board[0]
            || at[1] + resource.size[1] > board[1]
        {
            return Err(bad());
        }
        let params = &node["params"];
        let allowed: &[&str] = match resource.kind {
            Kind::Illustration(_) => &[],
            Kind::Strip { .. } => &["count", "highlight"],
        };
        if node.get("params").is_some() && !fields(params, allowed) {
            return Err(format!("{path} 的 {id} 节点参数无效。"));
        }
        total += match &resource.kind {
            Kind::Illustration(n) => *n,
            Kind::Strip { count, highlight } => {
                let count = count.resolve(params, "count", path, id)?;
                if highlight.resolve(params, "highlight", path, id)? > count {
                    return Err(format!("{path} 的 {id} 节点高亮格数不能超过总格数。"));
                }
                count
            }
        };
        if total > 50000 {
            return Err(format!("{path} 展开图元超过 50000 个。"));
        }
        mapping.insert(id, resource);
    }
    let mut occupied = HashSet::new();
    for edge in edges {
        let bad = || format!("{path} 含重复连线、悬空端口、错误方向或重复输入。");
        let id = edge["id"]
            .as_str()
            .filter(|s| identifier(s))
            .ok_or_else(bad)?;
        let (from, output) = endpoint(&edge["from"]).ok_or_else(bad)?;
        let (to, input) = endpoint(&edge["to"]).ok_or_else(bad)?;
        let source = mapping.get(from).and_then(|r| r.ports.get(output));
        let target = mapping.get(to).and_then(|r| r.ports.get(input));
        if !fields(edge, &["id", "from", "to", "routing"])
            || !ids.insert(id)
            || edge["routing"] != "auto"
            || from == to
            || !matches!(source, Some(Direction::Output | Direction::Both))
            || !matches!(target, Some(Direction::Input | Direction::Both))
            || !occupied.insert((to, input))
        {
            return Err(bad());
        }
    }
    Ok(())
}

//! Record only repeatable, successfully validated local edits. Recipes
//! contain neither object IDs nor file contents. Rebuild operations against
//! today's selection and pass them through the normal locking and history path.
use super::*;
use scidraw_geometry::round;

pub(super) enum Edit {
    Duplicate,
    Move([f64; 2]),
    Resize(Value),
    Arrange(Value),
    Order(Value),
    Appearance { style: Value, transform: Value },
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_default()
}
fn movable(n: &Value) -> bool {
    n["locks"]["position"] != true
}
fn angle(deg: f64) -> f64 {
    round((deg + 180.).rem_euclid(360.) - 180.)
}

impl Edit {
    pub(super) fn capture(doc: &Value, ops: &Value) -> Option<Self> {
        let list = array(ops);
        let first = list.first()?;
        let node = |key: &Value| array(&doc["nodes"]).iter().find(|n| n["id"] == *key);
        if first["op"] == "node.create" || first["op"] == "group.duplicate" {
            return Some(Self::Duplicate);
        }
        if list
            .iter()
            .all(|op| op["op"] == "node.move" || op["op"] == "group.move")
        {
            let key = first.get("anchor").unwrap_or(&first["id"]);
            let f = &node(key)?["frameMm"];
            return Some(Self::Move([
                round(num(&first["atMm"][0]) - num(&f["x"])),
                round(num(&first["atMm"][1]) - num(&f["y"])),
            ]));
        }
        if list.len() == 1 && first["op"] == "order.selection" {
            return Some(Self::Order(first["kind"].clone()));
        }
        if list.len() == 1 && first["op"] == "arrange.selection" {
            let mut op = first.clone();
            op.as_object_mut()?.remove("ids");
            return Some(Self::Arrange(op));
        }
        if let Some(size) = list
            .last()
            .filter(|op| op["op"] == "node.resize" && list.len() <= 2)
        {
            return Some(Self::Resize(size["patch"].clone()));
        }
        let mut style = Value::Null;
        let mut transform = Value::Null;
        for op in list {
            match text(&op["op"]) {
                "style.brush" => style = op["style"].clone(),
                "style.patch" if op["patch"].get("printScale").is_none() => {
                    style = op["patch"].clone()
                }
                "node.transform" if transform.is_null() => {
                    let n = node(&op["id"])?;
                    transform = op["patch"].clone();
                    for key in ["rotationDeg", "skewDeg"] {
                        if let Some(v) = transform.get_mut(key) {
                            *v = round(num(v) - num(&n[key])).into();
                        }
                    }
                }
                _ => return None,
            }
        }
        Some(Self::Appearance { style, transform })
    }
    pub(super) fn operations(&self, doc: &Value, ids: &[String]) -> Reply<Value> {
        let selected: HashSet<_> = ids.iter().map(String::as_str).collect();
        let nodes: Vec<_> = array(&doc["nodes"])
            .iter()
            .filter(|n| selected.contains(id(n)))
            .collect();
        let keys: Vec<_> = ids
            .iter()
            .filter(|i| nodes.iter().any(|n| id(n) == i.as_str()))
            .collect();
        let mut ops = Vec::new();
        match self {
            Self::Duplicate => ops.push(json!({"op":"group.duplicate","ids":keys})),
            Self::Move([dx, dy]) => {
                if let Some(n) = nodes.iter().find(|n| movable(n)) {
                    let f = &n["frameMm"];
                    ops.push(json!({"op":"group.move","ids":keys,"anchor":n["id"],"atMm":[round(num(&f["x"])+dx),round(num(&f["y"])+dy)]}));
                }
            }
            Self::Resize(patch) => {
                for n in nodes
                    .into_iter()
                    .filter(|n| movable(n) && n.get("snapshot").is_none())
                {
                    let mut size = patch.clone();
                    if scidraw_geometry::transform::constrained(n) {
                        let f = &n["frameMm"];
                        let ratio = num(&f["w"]) / num(&f["h"]);
                        if size.get("w").is_some() {
                            size["h"] = round(num(&size["w"]) / ratio).into();
                        } else {
                            size["w"] = round(num(&size["h"]) * ratio).into();
                        }
                    }
                    ops.push(json!({"op":"node.resize","id":n["id"],"patch":size}));
                }
            }
            Self::Arrange(op) => {
                let mut op = op.clone();
                op["ids"] = json!(keys);
                ops.push(op);
            }
            Self::Order(kind) => ops.push(json!({"op":"order.selection","ids":keys,"kind":kind})),
            Self::Appearance { style, transform } => {
                if !style.is_null() {
                    ops.push(json!({"op":"style.brush","ids":ids,"style":style}));
                }
                if !transform.is_null() {
                    for n in nodes.into_iter().filter(|n| movable(n)) {
                        let mut patch = transform.clone();
                        for key in ["rotationDeg", "skewDeg"] {
                            if let Some(v) = patch.get_mut(key) {
                                let next = num(&n[key]) + num(v);
                                *v = if key == "rotationDeg" {
                                    angle(next)
                                } else {
                                    round(next.clamp(-65., 65.))
                                }
                                .into();
                            }
                        }
                        for key in ["flipX", "flipY"] {
                            if patch.get(key).is_some() {
                                patch[key] = (n[key] != true).into();
                            }
                        }
                        ops.push(json!({"op":"node.transform","id":n["id"],"patch":patch}));
                    }
                }
            }
        }
        if ops.is_empty() {
            return Err(invalid("请先选择可编辑的对象"));
        }
        Ok(ops.into())
    }
}

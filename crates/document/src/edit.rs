//! A batch is evaluated in a private copy. Its temporary IDs, changed paths
//! and automatic layout are finalized before the engine checks the write scope.
use super::*;
use project::{edge, item, uid};
use scidraw_geometry as g;

pub(super) struct Candidate {
    labels: DefaultLabels,
    pub doc: Value,
    pub created: Vec<String>,
    pub bindings: BTreeMap<String, String>,
    pub rerouted: Value,
}

fn mm(v: &Value) -> Reply<f64> {
    v.as_f64().ok_or_else(|| invalid("请检查位置与参数"))
}
fn patch(target: &mut Value, fields: &Value) -> Reply<()> {
    let updates = fields.as_object().ok_or_else(|| invalid("需要对象格式"))?;
    target
        .as_object_mut()
        .ok_or_else(|| invalid("需要对象格式"))?
        .extend(updates.clone());
    Ok(())
}
fn position(v: &Value) -> Reply<Value> {
    if !g::point(v) {
        return Err(reject("LAYOUT_BLOCKED", "位置无效"));
    }
    Ok(json!([g::round(mm(&v[0])?), g::round(mm(&v[1])?)]))
}
fn unlocked(node: &Value, field: &str) -> Reply<()> {
    if node["locks"][field] == true {
        return Err(reject("OBJECT_LOCKED", "对象已锁定，请先在属性面板解锁"));
    }
    Ok(())
}
fn definition<'a>(catalog: &'a Value, n: &Value) -> Reply<&'a Value> {
    item(catalog, text(&n["type"]))
        .filter(|c| n.get("snapshot").is_none() || c["digest"] == n["snapshot"]["digest"])
        .ok_or_else(|| reject("PLUGIN_MISSING", "缺少原版本插件，当前仅显示快照"))
}

pub(super) fn build(
    before: &Value,
    catalog: &Value,
    ops: &[Value],
    labels: DefaultLabels,
) -> Reply<Candidate> {
    let mut candidate = Candidate {
        labels,
        doc: before.clone(),
        created: Vec::new(),
        bindings: BTreeMap::new(),
        rerouted: Value::Null,
    };
    for (i, op) in ops.iter().enumerate() {
        candidate.apply(catalog, op).map_err(|mut e| {
            e["opIndex"] = i.into();
            e
        })?;
    }
    normalize_numbers(&mut candidate.doc);
    project::validate(&candidate.doc, catalog)?;
    candidate.rerouted = project::rerouted(before, &candidate.doc, true)?;
    Ok(candidate)
}

impl Candidate {
    fn resolve(&self, v: &Value) -> String {
        self.bindings
            .get(text(v))
            .cloned()
            .unwrap_or_else(|| text(v).to_owned())
    }
    fn record(&mut self, op: &Value, key: &str) -> Reply<()> {
        if let Some(alias) = op.get("bind") {
            let valid = g::string(alias, 80)
                && text(alias).strip_prefix('$').is_some_and(|name| {
                    !name.is_empty()
                        && name
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
                });
            if !valid || self.bindings.contains_key(text(alias)) {
                return Err(invalid("临时名无效或重复"));
            }
            self.bindings.insert(text(alias).to_owned(), key.to_owned());
        }
        self.created.push(key.to_owned());
        Ok(())
    }
    fn node(&mut self, key: &str) -> Reply<&mut Value> {
        self.doc["nodes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|n| id(n) == key)
            .ok_or_else(|| reject("NOT_FOUND", "未找到节点"))
    }
    fn add(&mut self, node: Value) {
        self.doc["order"]
            .as_array_mut()
            .unwrap()
            .push(node["id"].clone());
        self.doc["nodes"].as_array_mut().unwrap().push(node);
    }
    fn create(&mut self, catalog: &Value, op: &Value) -> Reply<()> {
        if op["type"] == "core.photo" {
            keys(op, "op bind type atMm params photoData")?;
        } else {
            keys(op, "op bind type atMm params")?;
        }
        let def = item(catalog, text(&op["type"]))
            .filter(|d| d["kind"] != "template")
            .ok_or_else(|| reject("PLUGIN_MISSING", "组件不可用"))?;
        let b = &self.doc["boards"][0];
        let xy = if let Some(xy) = op.get("atMm") {
            xy.clone()
        } else {
            json!([
                (mm(&b["widthMm"])? - mm(&def["sizeMm"][0])?) / 2.,
                (mm(&b["heightMm"])? - mm(&def["sizeMm"][1])?) / 2.
            ])
        };
        if !g::point(&xy) || op.get("params").is_some_and(|p| !p.is_object()) {
            return Err(invalid("请检查位置与参数"));
        }
        let key = uid();
        let mut node = g::make_node(
            def,
            &xy,
            op.get("params").unwrap_or(&json!({})),
            &key,
            id(b),
        )?;
        if text(&def["type"]).starts_with("core.") && self.labels.strings.is_some() {
            node["name"] = self.labels.get(text(&def["label"])).into();
            // Duplicates carry the exact original parameters. A missing
            // labelLocale on an existing strip denotes Simplified Chinese.
            if node["type"] == "core.strip" && op.get("params").is_none() {
                self.labels.strip(&mut node["params"]);
            }
            for field in ["title", "text"] {
                if op["params"].get(field).is_none() {
                    if let Some(value) = def["defaults"][field].as_str() {
                        node["params"][field] = self.labels.get(value).into();
                    }
                }
            }
        }
        if node["type"] == "core.photo" {
            let image = op
                .get("photoData")
                .or_else(|| {
                    array(&self.doc["nodes"])
                        .iter()
                        .find(|n| {
                            n["type"] == "core.photo"
                                && ["key", "pixels", "original"]
                                    .iter()
                                    .all(|k| n["params"][k] == node["params"][k])
                        })
                        .and_then(|n| n.get("photoData"))
                })
                .ok_or_else(|| invalid("请重新打开原始照片"))?;
            node["photoData"] = image.clone();
        }
        self.record(op, &key)?;
        self.add(node);
        Ok(())
    }
    fn template(&mut self, catalog: &Value, op: &Value) -> Reply<()> {
        let ty = text(&op["type"]);
        let definition = &item(catalog, ty)
            .filter(|d| d["kind"] == "template")
            .ok_or_else(|| invalid("未找到模板"))?["definition"];
        let pack = ty.split('/').next().unwrap_or_default();
        let origin = json!([0, 0]);
        let offset = op.get("atMm").unwrap_or(&origin);
        let board = id(&self.doc["boards"][0]).to_owned();
        if definition["format"] == "scidraw.fragment" {
            return self.fragment(definition, &board, offset);
        }
        let mut ids = HashMap::new();
        for p in array(&definition["nodes"]) {
            let name = text(&p["type"]);
            let resource = name
                .strip_prefix("self:")
                .map(|name| format!("{pack}/{name}"))
                .unwrap_or_else(|| name.to_owned());
            let component =
                item(catalog, &resource).ok_or_else(|| reject("PLUGIN_MISSING", "缺少组件"))?;
            let at = json!([
                mm(&p["atMm"][0])? + mm(&offset[0])?,
                mm(&p["atMm"][1])? + mm(&offset[1])?
            ]);
            let key = uid();
            let node = g::make_node(
                component,
                &at,
                p.get("params").unwrap_or(&json!({})),
                &key,
                &board,
            )?;
            self.add(node);
            self.created.push(key.clone());
            ids.insert(id(p), key);
        }
        let ref_port = |v: &Value| -> Reply {
            let key = ids
                .get(text(&v[0]))
                .ok_or_else(|| reject("INVALID_PORT", "模板端点无效"))?;
            Ok(json!([key, v[1]]))
        };
        for e in array(&definition["edges"]) {
            let link = edge(ref_port(&e["from"])?, ref_port(&e["to"])?);
            self.doc["edges"].as_array_mut().unwrap().push(link);
        }
        Ok(())
    }
    fn fragment(&mut self, def: &Value, board: &str, offset: &Value) -> Reply<()> {
        let origin = position(offset)?;
        let (x, y) = (mm(&origin[0])?, mm(&origin[1])?);
        let mut sheet = json!({"boards":[self.doc["boards"][0]],"nodes":def["nodes"],"edges":def["edges"],"order":def["order"]});
        if let Some(g) = def.get("groups") {
            sheet["groups"] = g.clone();
        }
        // Pack inspection has already validated every reference. Rekey the
        // complete tree, including edges, snapshots and nested group members.
        let mut copy = pages::copied_page(sheet, board);
        for node in copy["nodes"].as_array_mut().unwrap() {
            let f = &mut node["frameMm"];
            f["x"] = g::round(x + mm(&f["x"])?).into();
            f["y"] = g::round(y + mm(&f["y"])?).into();
            self.created.push(id(node).to_owned());
        }
        for edge in copy["edges"].as_array_mut().unwrap() {
            for pt in edge["points"].as_array_mut().unwrap() {
                *pt = json!([g::round(x + mm(&pt[0])?), g::round(y + mm(&pt[1])?)]);
            }
        }
        for field in ["nodes", "edges", "order", "groups"] {
            if let Some(rows) = copy[field].as_array_mut().filter(|list| !list.is_empty()) {
                if self.doc.get(field).is_none() {
                    self.doc[field] = json!([]);
                }
                self.doc[field].as_array_mut().unwrap().append(rows);
            }
        }
        Ok(())
    }
    fn connect(&mut self, op: &Value) -> Reply<()> {
        keys(op, "op bind from to")?;
        if ![&op["from"], &op["to"]]
            .iter()
            .all(|a| strings(a, 2) && array(a).len() == 2)
        {
            return Err(invalid("端点格式错误"));
        }
        let port = |v: &Value| json!([self.resolve(&v[0]), v[1]]);
        let link = edge(port(&op["from"]), port(&op["to"]));
        self.record(op, id(&link))?;
        self.doc["edges"].as_array_mut().unwrap().push(link);
        Ok(())
    }
    fn set_waypoints(&mut self, key: &str, op: &Value) -> Reply<()> {
        keys(op, "op id points")?;
        let edge = self.doc["edges"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|n| id(n) == key)
            .ok_or_else(|| invalid("未找到连线"))?;
        if edge["locked"] == true {
            return Err(reject("OBJECT_LOCKED", "连线已锁定"));
        }
        let points = array(&op["points"]);
        if !op["points"].is_array() || points.len() > 32 || !points.iter().all(g::point) {
            return Err(invalid("折点位置无效"));
        }
        edge["points"] = Value::Array(points.iter().map(position).collect::<Reply<_>>()?);
        edge["routing"] = if points.is_empty() {
            "auto".into()
        } else {
            "manual".into()
        };
        Ok(())
    }
    fn delete(&mut self, key: &str) -> Reply<()> {
        let n = all(&self.doc).find(|n| id(n) == key);
        let incident = |e: &Value| e["from"][0] == key || e["to"][0] == key;
        if n.is_none_or(|n| {
            n["locked"] == true || n["locks"]["position"] == true || n["locks"]["params"] == true
        }) || array(&self.doc["edges"])
            .iter()
            .any(|e| e["locked"] == true && incident(e))
        {
            return Err(reject("OBJECT_LOCKED", "请先解锁对象与连线"));
        }
        groups::remove_member(&mut self.doc, key);
        self.doc["nodes"]
            .as_array_mut()
            .unwrap()
            .retain(|n| id(n) != key);
        self.doc["order"]
            .as_array_mut()
            .unwrap()
            .retain(|v| v != key);
        self.doc["edges"]
            .as_array_mut()
            .unwrap()
            .retain(|e| id(e) != key && !incident(e));
        Ok(())
    }
    fn apply(&mut self, catalog: &Value, op: &Value) -> Reply<()> {
        let kind = op["op"].as_str().ok_or_else(|| invalid("操作格式无效"))?;
        let key = self.resolve(&op["id"]);
        let p = &op["patch"];
        match kind {
            "node.create" => self.create(catalog, op)?,
            "template.insert" => self.template(catalog, op)?,
            "edge.connect" => self.connect(op)?,
            "node.setParams" | "node.setText" => {
                let n = self.node(&key)?;
                let def = definition(catalog, n)?;
                unlocked(n, "params")?;
                // A text-only edit from a legacy client must never leave an
                // unrelated typeset vector attached to the new expression.
                if n["type"] == "core.math" {
                    if p.get("tex").is_some() && p.get("text").is_none() {
                        return Err(invalid("修改公式矢量时须同时提供源式"));
                    }
                    let changes = if kind == "node.setText" { op } else { p };
                    if changes.get("tex").is_none()
                        && changes
                            .get("text")
                            .is_some_and(|v| v != &n["params"]["text"])
                    {
                        if let Some(params) = n["params"].as_object_mut() {
                            params.remove("tex");
                        }
                    }
                }
                if kind == "node.setText" {
                    keys(op, "op id text")?;
                    let field = if n["params"].get("title").is_some() {
                        "title"
                    } else {
                        "text"
                    };
                    n["params"][field] = op["text"].clone();
                } else {
                    keys(op, "op id patch")?;
                    if !p.as_object().is_some_and(|m| !m.is_empty()) {
                        return Err(invalid("缺少参数"));
                    }
                    if n["type"] == "core.photo"
                        && ["key", "pixels", "original"]
                            .iter()
                            .any(|k| p.get(k).is_some_and(|v| v != &n["params"][k]))
                    {
                        return Err(invalid("不可修改原始照片或像素尺寸"));
                    }
                    patch(&mut n["params"], p)?;
                    // Keep the original v1 representation for the default captions.
                    if n["type"] == "core.strip" && p["labelLocale"] == "zh-CN" {
                        if let Some(params) = n["params"].as_object_mut() {
                            params.remove("labelLocale");
                        }
                    }
                }
                g::refresh(n, def)?;
            }
            "node.move" => {
                keys(op, "op id atMm")?;
                let n = self.node(&key)?;
                unlocked(n, "position")?;
                let xy = position(&op["atMm"])?;
                n["frameMm"]["x"] = xy[0].clone();
                n["frameMm"]["y"] = xy[1].clone();
            }
            "node.vertex" => {
                let n = self.node(&key)?;
                for k in ["params", "position", "style"] {
                    unlocked(n, k)?;
                }
                g::vertices::edit(n, op)?;
            }
            "node.transform" => {
                keys(op, "op id patch")?;
                keys(p, "rotationDeg skewDeg flipX flipY lockAspect")?;
                let n = self.node(&key)?;
                unlocked(n, "position")?;
                patch(n, p)?;
            }
            "node.resize" => {
                let n = self.node(&key)?;
                unlocked(n, "position")?;
                if n.get("snapshot").is_some() {
                    return Err(invalid("插件尺寸由资源定义"));
                }
                keys(p, "w h")?;
                patch(&mut n["frameMm"], p)?;
            }
            "node.rename" => {
                let n = self.node(&key)?;
                if !g::string(&op["name"], 200) || text(&op["name"]).trim().is_empty() {
                    return Err(invalid("名称不能为空"));
                }
                n["name"] = op["name"].clone();
            }
            "style.patch" => {
                let n = self.node(&key)?;
                unlocked(n, "style")?;
                let def = definition(catalog, n)?;
                patch(&mut n["overrides"], p)?;
                g::refresh(n, def)?;
            }
            "lock.patch" => {
                if let Some(edge) = self.doc["edges"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|e| id(e) == key)
                {
                    edge["locked"] = p["position"].clone();
                } else {
                    patch(&mut self.node(&key)?["locks"], p)?;
                }
            }
            "edge.setWaypoints" => self.set_waypoints(&key, op)?,
            "guide.add" | "guide.move" | "guide.delete" | "guide.clear" => {
                guides::apply(&mut self.doc, op)?
            }
            "order.selection" => groups::reorder(&mut self.doc, op)?,
            "group.create" | "group.release" => groups::change(&mut self.doc, op)?,
            "group.move" => layout::move_group(&mut self.doc, op)?,
            "group.duplicate" => {
                keys(op, "op ids")?;
                self.created
                    .extend(groups::duplicate(&mut self.doc, &op["ids"])?);
            }
            "group.delete" => {
                keys(op, "op ids")?;
                let targets = groups::selection(&self.doc, &op["ids"])?;
                let remove: Vec<_> = targets
                    .into_iter()
                    .flat_map(|u| u.nodes)
                    .map(|i| id(&self.doc["nodes"][i]).to_owned())
                    .collect();
                for member in remove {
                    self.delete(&member)?;
                }
            }
            "arrange.selection" => layout::arrange(&mut self.doc, op)?,
            "shape.boolean" => self.created.push(boolean::apply(&mut self.doc, op)?),
            "style.brush" => brush::apply(&mut self.doc, op)?,
            "board.publication" => layout::publication(&mut self.doc, op)?,
            "palette.apply" => palette(&mut self.doc, op)?,
            "layout.reflow" => layout::reflow(&mut self.doc, op, &self.bindings, &self.created)?,
            "board.setSize" => {
                keys(p, "widthMm heightMm")?;
                patch(&mut self.doc["boards"][0], p)?;
            }
            "document.rename" => self.doc["title"] = op["title"].clone(),
            "object.delete" => self.delete(&key)?,
            _ => return Err(invalid(&format!("不支持的操作 {kind}"))),
        }
        Ok(())
    }
}

/// Cycle through an explicit set of colors in selection order. Skip locked
/// styles and portable snapshots without changing their resource definitions.
fn palette(doc: &mut Value, op: &Value) -> Reply<()> {
    keys(op, "op ids colors field")?;
    let colors = array(&op["colors"]);
    let field = text(&op["field"]);
    if !(1..=16).contains(&colors.len())
        || !colors.iter().all(g::color)
        || !matches!(field, "theme" | "accent" | "fill" | "ink")
        || !strings(&op["ids"], 4000)
    {
        return Err(invalid("请选择有效配色及应用范围"));
    }
    let default_order: Vec<_> = array(&doc["order"])
        .iter()
        .map(text)
        .chain(array(&doc["edges"]).iter().map(id))
        .map(str::to_owned)
        .collect();
    let ids = if array(&op["ids"]).is_empty() {
        default_order
    } else {
        array(&op["ids"])
            .iter()
            .map(|s| text(s).to_owned())
            .collect()
    };
    let mut targets = HashMap::new();
    for key in ["nodes", "edges"] {
        for (i, o) in array(&doc[key]).iter().enumerate() {
            targets.insert(id(o).to_owned(), (key, i));
        }
    }
    let mut index = 0;
    for key in ids {
        let (kind, i) = targets
            .remove(&key)
            .ok_or_else(|| invalid("颜色目标失效或重复"))?;
        let item = &mut doc[kind][i];
        if item["locked"] == true
            || item["locks"]["style"] == true
            || item.get("snapshot").is_some()
        {
            continue;
        }
        let color = colors[index % colors.len()].clone();
        if kind == "edges" {
            if field == "fill" {
                continue;
            }
            item["color"] = color;
        } else {
            let ty = text(&item["type"]);
            let target = if field != "theme" {
                field
            } else if matches!(ty, "core.text" | "core.math") {
                "ink"
            } else if ty == "core.vector" && item["params"]["stroke"] != true {
                "fill"
            } else {
                "accent"
            };
            if matches!(ty, "core.text" | "core.math") && target != "ink" {
                continue;
            }
            if (ty == "core.photo" && target != "accent")
                || (ty == "core.chart" && target == "fill")
            {
                continue;
            }
            if ty == "core.vector"
                && ((target == "fill" && item["params"]["fill"] != true)
                    || (target == "accent" && item["params"]["stroke"] != true)
                    || target == "ink")
            {
                continue;
            }
            item["overrides"][target] = color;
        }
        index += 1;
    }
    if index == 0 {
        return Err(invalid("没有可着色的对象，请检查样式锁与着色部位"));
    }
    Ok(())
}

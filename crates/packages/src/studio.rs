//! A template is a self-contained selection, never a deserialized transaction.
//! On disk the nodes follow the document schema. Detached snapshots are kept
//! separately and must be referenced exactly once, just like a project.
use super::{fields, inspect, label, MAX_RESOURCE};
use scidraw_archive::{digest, pack};
use scidraw_geometry::{round, route};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

pub(super) const FORMAT: &str = "scidraw.fragment";
const SOURCE: &str = "templates/selection.json";
const PERSONAL: &str = "LicenseRef-SciDraw-Personal";
const TEAM: &str = "LicenseRef-SciDraw-Team";
const BAD: &str = "选区模板缺少内容或含有无效字段。";
const EMPTY: &str = "请先在画板上选择至少一个图形。";
const INVALID: &str = "选区与当前画板不符，请重新选择。";

fn entries(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn mm(value: &Value) -> Result<f64, String> {
    value
        .as_f64()
        .filter(|v| (0.0..=1000.).contains(v))
        .ok_or_else(|| BAD.into())
}

fn dimension(value: &Value) -> Result<f64, String> {
    let v = mm(value)?;
    if v < 0.05 {
        return Err(BAD.into());
    }
    Ok(v)
}

fn category(value: &Value) -> bool {
    label(value) && !matches!(text(value).trim(), "favorites" | "recent")
}

/// Only validate after restoring all snapshots. Even third-party templates
/// are checked against the real document engine without installing code.
pub(super) fn resolve(body: &mut Value) -> Result<(), String> {
    if !fields(
        body,
        &[
            "format",
            "boardMm",
            "category",
            "nodes",
            "order",
            "edges",
            "groups",
            "snapshots",
        ],
    ) || !category(&body["category"])
        || entries(&body["nodes"]).is_empty()
    {
        return Err(BAD.into());
    }
    let [w, h] = entries(&body["boardMm"]) else {
        return Err(BAD.into());
    };
    let (w, h) = (dimension(w)?, dimension(h)?);
    let Some(Value::Object(mut snapshots)) = body.as_object_mut().unwrap().remove("snapshots")
    else {
        return Err(BAD.into());
    };
    for node in body["nodes"].as_array_mut().unwrap() {
        if node["type"] == "core.photo" || node.get("photoData").is_some() {
            return Err("模板不能包含原始照片，请将照片另存为工程。".into());
        }
        if node.get("snapshot").is_some() {
            return Err(BAD.into());
        }
        if let Some(path) = node.get("snapshotRef") {
            let source = snapshots
                .remove(text(path))
                .ok_or("模板引用的快照不存在或重复。")?;
            node["snapshot"] = source;
        }
        let frame = &node["frameMm"];
        if mm(&frame["x"])? + dimension(&frame["w"])? > w + 0.0001
            || mm(&frame["y"])? + dimension(&frame["h"])? > h + 0.0001
        {
            return Err("模板图形超出了选区范围。".into());
        }
    }
    if !snapshots.is_empty() {
        return Err("模板包含未引用的快照。".into());
    }
    for edge in entries(&body["edges"]) {
        for point in entries(&edge["points"]) {
            if mm(&point[0])? > w || mm(&point[1])? > h {
                return Err("模板折点超出了选区范围。".into());
            }
        }
    }
    // A cropped object may be smaller than the 10 mm minimum for a document.
    let doc = json!({
        "format":"scidraw","schemaVersion":1,"documentId":"selection","revision":0,
        "title":body["category"],"boards":[{"id":"b1","profile":"template","widthMm":w.max(10.),"heightMm":h.max(10.)}],
        "nodes":body["nodes"], "edges":body["edges"],"order":body["order"], "groups":body["groups"]
    });
    scidraw_document::validate_artboard(doc).map_err(|e| format!("选区模板校验失败。{e}"))
}

struct Bounds {
    min: [f64; 2],
    max: [f64; 2],
}
impl Bounds {
    fn extend(&mut self, point: [f64; 2]) {
        for (axis, v) in point.into_iter().enumerate() {
            self.min[axis] = self.min[axis].min(v);
            self.max[axis] = self.max[axis].max(v);
        }
    }
    fn size(&self) -> Value {
        json!([
            round(self.max[0] - self.min[0]),
            round(self.max[1] - self.min[1])
        ])
    }
}

// Keep whole subtrees only. A partially selected group must never cause
// sibling objects to be serialized into an exported pack without consent.
fn groups(doc: &Value, names: &mut HashMap<String, String>) -> Vec<Value> {
    let source = entries(&doc["groups"]);
    let mut result = vec![];
    loop {
        let count = result.len();
        for item in source {
            let id = text(&item["id"]);
            if names.contains_key(id) {
                continue;
            }
            let Some(members) = entries(&item["members"])
                .iter()
                .map(|key| names.get(text(key)).cloned())
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            let replacement = format!("g{}", result.len() + 1);
            result.push(json!({"id":replacement,"members":members}));
            names.insert(id.to_owned(), replacement);
        }
        if result.len() == count {
            return result;
        }
    }
}

fn selection(doc: &Value, selected: &Value, category: &Value) -> Result<Value, String> {
    let ids: HashSet<_> = entries(selected).iter().map(text).collect();
    if ids.is_empty() {
        return Err(EMPTY.into());
    }
    if ids.contains("")
        || ids.len() != entries(selected).len()
        || entries(&doc["nodes"])
            .iter()
            .chain(entries(&doc["edges"]))
            .filter(|x| ids.contains(text(&x["id"])))
            .count()
            != ids.len()
    {
        return Err(INVALID.into());
    }
    let mut bounds = Bounds {
        min: [1000.; 2],
        max: [0.; 2],
    };
    let mut nodes = Vec::new();
    let mut names = HashMap::new();
    let mut snapshots = Map::new();
    for n in entries(&doc["nodes"]) {
        let key = text(&n["id"]);
        if !ids.contains(key) {
            continue;
        }
        if n["type"] == "core.photo" {
            return Err("插件不包含照片。请仅选择模板图形，或另存工程以保留照片。".into());
        }
        let mut node = n.clone();
        let f = &node["frameMm"];
        let x = mm(&f["x"])?;
        let y = mm(&f["y"])?;
        bounds.extend([x, y]);
        bounds.extend([x + dimension(&f["w"])?, y + dimension(&f["h"])?]);
        // Keep both the original frame and the transformed shape on the
        // template board. Shadows are offset in board coordinates.
        let [u, v, w, h] = scidraw_geometry::transform::visual_frame(n);
        let shadow = &n["overrides"]["shadow"];
        let dx = shadow["x"].as_f64().unwrap_or_default();
        let dy = shadow["y"].as_f64().unwrap_or_default();
        bounds.extend([u + dx.min(0.), v + dy.min(0.)]);
        bounds.extend([u + w + dx.max(0.), v + h + dy.max(0.)]);
        let id = format!("n{}", nodes.len() + 1);
        node["id"] = id.clone().into();
        node["boardId"] = "b1".into();
        names.insert(key.to_owned(), id);
        nodes.push(node);
    }
    if nodes.is_empty() {
        return Err(EMPTY.into());
    }
    let order: Vec<_> = entries(&doc["order"])
        .iter()
        .filter_map(|x| names.get(text(x)).cloned())
        .collect();
    // Only selected shapes can obstruct a connector in the preview and pack.
    // Keep snapshots attached until the router has resolved their ports.
    let mut scene = json!({"boards":doc["boards"]});
    scene["nodes"] = Value::Array(nodes);
    let mut edges = vec![];
    for e in entries(&doc["edges"]) {
        let (Some(from), Some(to)) = (names.get(text(&e["from"][0])), names.get(text(&e["to"][0])))
        else {
            continue;
        };
        let mut edge = e.clone();
        edge["from"][0] = from.clone().into();
        edge["to"][0] = to.clone().into();
        edge["id"] = format!("e{}", edges.len() + 1).into();
        // Include reverse paths and manual bends that reach beyond all node
        // frames so insertion at a paper edge will not clip a connector.
        let line = route(&scene, &edge).map_err(|error| text(&error["message"]).to_owned())?;
        for p in entries(&line) {
            bounds.extend([mm(&p[0])?, mm(&p[1])?]);
        }
        edges.push(edge);
    }
    let nodes = &mut scene["nodes"];
    for node in nodes.as_array_mut().ok_or(INVALID)? {
        if let Some(snapshot) = node.as_object_mut().ok_or(INVALID)?.remove("snapshot") {
            let path = format!("snapshots/{}.json", text(&node["id"]));
            node["snapshotRef"] = path.clone().into();
            snapshots.insert(path, snapshot);
        }
        let f = &mut node["frameMm"];
        f["x"] = round(mm(&f["x"])? - bounds.min[0]).into();
        f["y"] = round(mm(&f["y"])? - bounds.min[1]).into();
    }
    for edge in &mut edges {
        for p in edge["points"].as_array_mut().ok_or(INVALID)? {
            *p = json!([
                round(mm(&p[0])? - bounds.min[0]),
                round(mm(&p[1])? - bounds.min[1])
            ]);
        }
    }
    let groups = groups(doc, &mut names);
    Ok(
        json!({"format":FORMAT,"category":category,"boardMm":bounds.size(),"nodes":nodes,
        "edges":edges,"groups":groups,"order":order,"snapshots":snapshots}),
    )
}

/// Construct a deterministic pack from the active page and the actual selected
/// IDs. The caller checks the page and revision before passing the document.
pub(super) fn has_design(value: &Value) -> bool {
    entries(&value["nodes"]).iter().any(|n| {
        n["rotationDeg"].as_f64().is_some_and(|d| d != 0.)
            || ["skewDeg", "flipX", "flipY", "lockAspect"]
                .iter()
                .any(|key| n.get(key).is_some())
            || scidraw_geometry::effects::FIELDS
                .iter()
                .any(|key| n["overrides"].get(key).is_some())
    })
}
pub(super) fn has_label_locale(value: &Value) -> bool {
    entries(&value["nodes"])
        .iter()
        .any(|n| n["type"] == "core.strip" && n["params"].get("labelLocale").is_some())
}
pub(super) fn has_chart(value: &Value) -> bool {
    entries(&value["nodes"])
        .iter()
        .any(|n| n["type"] == "core.chart")
}
pub(super) fn has_pen_width(value: &Value) -> bool {
    entries(&value["nodes"])
        .iter()
        .any(|n| n["overrides"].get("strokePt").is_some())
        || entries(&value["edges"])
            .iter()
            .any(|e| e.get("strokePt").is_some())
}

pub fn create_template(doc: &Value, selected: &Value, spec: &Value) -> Result<Vec<u8>, String> {
    if !fields(spec, &["name", "author", "category", "tags", "license"]) {
        return Err("模板设置含有不支持的字段。".into());
    }
    let name = &spec["name"];
    let category_name = spec
        .get("category")
        .cloned()
        .unwrap_or_else(|| json!("我的模板"));
    let author = spec
        .get("author")
        .cloned()
        .unwrap_or_else(|| json!("本机用户"));
    let tags = spec.get("tags").cloned().unwrap_or_else(|| json!(["模板"]));
    if !label(name)
        || !label(&author)
        || !category(&category_name)
        || !tags.is_array()
        || entries(&tags).len() > 64
        || !entries(&tags).iter().all(label)
    {
        return Err("请填写有效的模板名称、分类和作者，关键词最多 64 个。".into());
    }
    let license = spec.get("license").map(text).unwrap_or(PERSONAL);
    let rights = match license {
        PERSONAL => "供作者本人重复使用。允许保存和交换图稿中的快照及导出图稿。向他人分发插件包需取得作者许可。",
        TEAM => "允许作者和经其授权的协作者在项目内交换、安装和修改模板，保存、交换图稿中的快照及导出图稿。向其他人分发插件包需取得作者许可。",
        _ => return Err("请指定模板的授权范围。".into()),
    };
    let terms = format!(
        "{}\n{} · {}\n{rights}\n内嵌的第三方资源仍需遵守原作者的授权条件。\n",
        text(name),
        text(&author),
        license
    );
    let resource = selection(doc, selected, &category_name)?;
    let payload = serde_json::to_vec(&resource).map_err(|e| e.to_string())?;
    if payload.len() > MAX_RESOURCE {
        return Err("选区模板超过 1 MiB，请减少所选图形或拆分为多个模板。".into());
    }
    // Distinct selections with the same display name coexist. Moving the
    // complete selection on paper has no effect on the local package ID.
    let identity = digest(
        &serde_json::to_vec(&json!([terms, tags, digest(&payload)])).map_err(|e| e.to_string())?,
    );
    let minimum = if has_design(&resource) {
        "1.6.0"
    } else if has_label_locale(&resource) {
        "1.5.0"
    } else if has_chart(&resource) {
        "1.4.0"
    } else if has_pen_width(&resource) {
        "1.0.0"
    } else {
        "0.8.0"
    };
    let manifest = json!({
        "id":format!("local.scidraw.t-{}",&identity[..24]),"version":"1.0.0","apiVersion":1,
        "minAppVersion":minimum,"name":name,"author":author,"license":license,
        "rights":{"snapshot":true,"shareSnapshot":true,"export":true},"permissions":[],
        "contributes":[{"id":"selection","kind":"template","label":name,"tags":tags,"src":SOURCE}]
    });
    let data = pack(&BTreeMap::from([
        (
            "manifest.json".into(),
            serde_json::to_vec(&manifest).map_err(|e| e.to_string())?,
        ),
        ("LICENSE.txt".into(), terms.into_bytes()),
        (SOURCE.into(), payload),
    ]))?;
    // The export path uses exactly the same import gate as an installation.
    inspect(&data, |_, _, _| Err("选区模板包含意外的 SVG。".into()))?;
    Ok(data)
}

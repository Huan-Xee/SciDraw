//! Validation shared by opening, undo/redo and candidate edits.
//! Neither a bundled icon nor a detached snapshot grants access to a plug-in.
use super::*;
use scidraw_geometry as g;
use uuid::Uuid;

pub(super) fn uid() -> String {
    Uuid::new_v4().to_string()
}
pub(super) fn item<'a>(catalog: &'a Value, key: &str) -> Option<&'a Value> {
    if matches!(key, "core.vector" | "core.chart" | "core.photo") || key.starts_with("core.lib-") {
        return g::get(key);
    }
    array(catalog).iter().find(|c| c["type"] == key)
}

pub(super) fn edge(from: Value, to: Value) -> Value {
    json!({"id":uid(),"from":from,"to":to,"points":[],"routing":"auto","locked":false})
}

fn blank(width: &Value, height: &Value, title: &Value) -> Value {
    json!({
        "format":"scidraw", "schemaVersion":1, "documentId":uid(),"revision":0,"title":title,
        "boards":[{"id":"b1","widthMm":width,"heightMm":height,"profile":"manuscript-156"}],
        "nodes":[], "edges":[], "order":[]
    })
}

pub(super) fn new_document(catalog: &Value, args: &Value, labels: DefaultLabels) -> Reply {
    if args["demo"] == true {
        return demo(catalog, labels);
    }
    Ok(blank(
        args.get("width").unwrap_or(&json!(156)),
        args.get("height").unwrap_or(&json!(96)),
        args.get("title")
            .unwrap_or(&json!(labels.get("未命名图稿"))),
    ))
}

pub(super) fn demo(catalog: &Value, labels: DefaultLabels) -> Reply {
    let mut doc = blank(
        &json!(156),
        &json!(96),
        &json!(labels.get("多起点预测 · 采样区间")),
    );
    let mut nodes = vec![];
    let mut order = vec![];
    let mut node =
        |ty: &str, [x, y, w, h]: [f64; 4], params: Value, overrides: Value, name: &str| -> Reply {
            let def = item(catalog, ty).ok_or_else(|| invalid("缺少示例组件"))?;
            let key = uid();
            let mut n = g::make_node(def, &json!([x, y]), &params, &key, "b1")?;
            n["frameMm"]["w"] = w.into();
            n["frameMm"]["h"] = h.into();
            n["overrides"] = overrides;
            n["name"] = labels
                .get(if name.is_empty() {
                    text(&def["label"])
                } else {
                    name
                })
                .into();
            nodes.push(n);
            order.push(key.clone());
            Ok(key.into())
        };
    node(
        "core.text",
        [8., 8., 58., 7.],
        json!({"text":labels.get("多起点预测的共享区间")}),
        json!({"size":13,"weight":600}),
        "图题",
    )?;
    node(
        "core.text",
        [9., 16., 56., 5.],
        json!({"text":"Multi-origin forecasting"}),
        json!({"size":8,"ink":"#687D98"}),
        "英文副题",
    )?;
    node(
        "core.shape",
        [12., 24., 132., 0.45],
        json!({"shape":"rect"}),
        json!({"fill":"#B8C9DC","accent":"#B8C9DC"}),
        "分隔线",
    )?;
    let matrix = node(
        "core.matrix",
        [13., 38., 17., 18.],
        json!({}),
        json!({}),
        "",
    )?;
    node(
        "core.text",
        [7., 58., 29., 6.],
        json!({"text":labels.get("输入序列")}),
        json!({"size":8}),
        "输入标注",
    )?;
    let mut strip_params = json!({});
    labels.strip(&mut strip_params);
    let strip = node(
        "core.strip",
        [45., 42.5, 98., 9.],
        strip_params,
        json!({}),
        "",
    )?;
    node(
        "core.text",
        [11., 81., 49., 6.],
        json!({"text":labels.get("两项均以目标段长为分母")}),
        json!({"size":7.5,"ink":"#687D98"}),
        "图注",
    )?;
    node(
        "core.text",
        [125., 81., 20., 6.],
        json!({"text":"Fig. 01"}),
        json!({"size":8,"weight":600,"ink":g::BLUE}),
        "图号",
    )?;
    doc["nodes"] = Value::Array(nodes);
    doc["order"] = order.into();
    doc["edges"] = json!([edge(json!([matrix, "out"]), json!([strip, "in"]))]);
    Ok(doc)
}

fn qualified_type(ty: &str) -> bool {
    let segment = |s: &str| {
        s.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    };
    let Some((pack, resource)) = ty.split_once('/') else {
        return false;
    };
    let Some((name, version)) = pack.split_once('@') else {
        return false;
    };
    name.contains('.')
        && name.split('.').all(segment)
        && segment(resource)
        && version.split('.').count() == 3
        && version
            .split('.')
            .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

fn nonempty(v: &Value) -> bool {
    g::string(v, 200) && !text(v).trim().is_empty()
}
fn portable(node: &Value) -> Reply<()> {
    let s = &node["snapshot"];
    if !qualified_type(text(&node["type"])) {
        return Err(invalid("资源标识无效"));
    }
    if node["snapshotRef"] != format!("snapshots/{}.json", id(node)) || s.is_null() {
        return Err(reject("PLUGIN_MISSING", "缺少快照"));
    }
    g::validate_snapshot(s)?;
    keys(&s["rights"], "snapshot shareSnapshot export")?;
    if !nonempty(&s["author"]) || !nonempty(&s["license"]) || !s["digest"].is_string() {
        return Err(invalid("快照来源无效"));
    }
    let mut ports = HashSet::new();
    for p in array(&s["ports"]) {
        keys(p, "id direction at")?;
        if !ports.insert(id(p)) {
            return Err(reject("INVALID_PORT", "快照端口重复"));
        }
    }
    for part in array(&s["parts"]) {
        if part["kind"] == "path" {
            keys(part, "kind d stroke fill sw")?
        } else {
            keys(part, "kind x y w h r stroke fill sw")?;
            if !part["w"].as_f64().is_some_and(|v| v > 0.)
                || !part["h"].as_f64().is_some_and(|v| v > 0.)
                || part.get("r").is_some_and(|v| !g::num(v, 0., 1000.))
            {
                return Err(invalid("快照尺寸无效"));
            }
        }
        if part.get("sw").is_some_and(|v| !g::num(v, 0., 20.)) {
            return Err(invalid("快照线宽无效"));
        }
    }
    let params = node["params"]
        .as_object()
        .ok_or_else(|| invalid("快照参数无效"))?;
    if !params.is_empty() {
        // Detached v1 strips retain the same numeric limits even when no pack is installed.
        keys(&node["params"], "count highlight")?;
        g::validate_params(&json!({"type":"core.strip","params":params}), None)?;
    }
    Ok(())
}

fn validate_node(n: &Value, b: &Value, catalog: &Value) -> Reply<()> {
    keys(n,"id boardId parentId type name params frameMm rotationDeg skewDeg flipX flipY lockAspect locks styleRef overrides snapshotRef snapshot photoData")?;
    if n["type"] == "core.photo" {
        scidraw_archive::photo::bytes(&n["photoData"], &n["params"])
            .map_err(|msg| invalid(&msg))?;
    } else if n.get("photoData").is_some() {
        return Err(invalid("不允许附带照片数据"));
    }
    if n["boardId"] != b["id"]
        || n.get("parentId") != Some(&Value::Null)
        || !g::effects::valid_transform(n)
        || !g::string(&n["name"], 200)
        || !g::string(&n["type"], 200)
        || n["styleRef"] != "paper"
    {
        return Err(invalid("节点元数据无效"));
    }
    let f = &n["frameMm"];
    keys(f, "x y w h")?;
    for (offset, extent, bound) in [("x", "w", "widthMm"), ("y", "h", "heightMm")] {
        if !g::num(&f[offset], 0., 1000.)
            || !g::num(&f[extent], 0.05, 1000.)
            || f[offset].as_f64().unwrap() + f[extent].as_f64().unwrap()
                > b[bound].as_f64().unwrap() + 0.0001
        {
            let mut e = reject(
                "LAYOUT_BLOCKED",
                &format!("{} 超出画板，请移回画板内或增大画板", text(&n["name"])),
            );
            e["objectId"] = n["id"].clone();
            return Err(e);
        }
    }
    keys(&n["locks"], "position params style")?;
    if !["position", "params", "style"]
        .iter()
        .all(|k| n["locks"][k].is_boolean())
    {
        return Err(invalid("对象锁无效"));
    }
    keys(
        &n["overrides"],
        "fill ink accent size weight printScale strokePt radiusMm gradient shadow opacity",
    )?;
    for (k, v) in n["overrides"].as_object().unwrap() {
        let ok = match k.as_str() {
            "printScale" => n.get("snapshot").is_none() && g::num(v, 0.01, 100.),
            "strokePt" => {
                n.get("snapshot").is_none()
                    && !matches!(text(&n["type"]), "core.math" | "core.text")
                    && (n["type"] != "core.vector" || n["params"]["stroke"] == true)
                    && g::stroke_pt(v)
            }
            _ if g::effects::FIELDS.contains(&k.as_str()) => {
                g::effects::supports(n, k) && g::effects::valid(k, v)
            }
            _ => brush::valid_field(k, v),
        };
        if !ok {
            return Err(invalid("样式字段无效"));
        }
    }
    let ty = text(&n["type"]);
    let def = item(catalog, ty);
    if ty.starts_with("core.") {
        if def.is_none() || n.get("snapshot").is_some() || n.get("snapshotRef").is_some() {
            return Err(invalid("未识别的内置组件"));
        }
    } else {
        portable(n)?
    }
    g::validate_params(n, def.filter(|c| c["digest"] == n["snapshot"]["digest"]))
}

pub(super) fn validate(doc: &Value, catalog: &Value) -> Reply {
    keys(
        doc,
        "format schemaVersion documentId revision title boards nodes edges order groups guides",
    )?;
    if doc["format"] != "scidraw"
        || doc["schemaVersion"] != 1
        || !g::id(&doc["documentId"])
        || number(&doc["revision"]).is_none()
        || !nonempty(&doc["title"])
    {
        return Err(invalid("工程格式不受支持"));
    }
    let [b] = array(&doc["boards"]) else {
        return Err(invalid("每个画板应有一条尺寸记录"));
    };
    keys(b, "id widthMm heightMm profile")?;
    if !g::id(&b["id"])
        || !g::num(&b["widthMm"], 10., 1000.)
        || !g::num(&b["heightMm"], 10., 1000.)
        || !g::string(&b["profile"], 200)
    {
        return Err(invalid("画板尺寸应在 10 至 1000 mm 之间"));
    }
    let nodes = array(&doc["nodes"]);
    let edges = array(&doc["edges"]);
    if !doc["nodes"].is_array()
        || nodes.len() > 1000
        || !doc["edges"].is_array()
        || edges.len() > 3000
    {
        return Err(invalid("超过节点或连线数量上限"));
    }
    let mut ids = HashSet::new();
    if !all(doc).all(|node| g::id(&node["id"]) && ids.insert(id(node))) {
        return Err(invalid("重复或非法对象标识"));
    }
    let order = array(&doc["order"]);
    let ordered: HashSet<_> = order.iter().map(text).collect();
    if !doc["order"].is_array()
        || order.len() != nodes.len()
        || ordered.len() != order.len()
        || nodes.iter().any(|n| !ordered.contains(id(n)))
    {
        return Err(invalid("绘制顺序无效"));
    }
    for node in nodes {
        validate_node(node, b, catalog)?;
    }
    let mut linked = HashSet::new();
    for e in edges {
        keys(
            e,
            "id from to points routing locked color printScale strokePt",
        )?;
        let points = array(&e["points"]);
        if ![&e["from"], &e["to"]]
            .iter()
            .all(|a| array(a).len() == 2 && array(a).iter().all(g::id))
            || !e["points"].is_array()
            || points.len() > 32
            || !points.iter().all(g::point)
            || !e["locked"].is_boolean()
            || e.get("printScale").is_some_and(|s| !g::num(s, 0.01, 100.))
            || e.get("strokePt").is_some_and(|s| !g::stroke_pt(s))
            || e.get("color").is_some_and(|c| !g::color(c))
            || e["routing"] != if points.is_empty() { "auto" } else { "manual" }
        {
            return Err(invalid("无效连线"));
        }
        if !linked.insert((text(&e["to"][0]), text(&e["to"][1]))) {
            return Err(reject("INVALID_PORT", "该输入端口已有连接"));
        }
    }
    super::groups::validate(doc)?;
    super::guides::validate(doc)?;
    g::scene(doc)
}

/// Route changes may affect other objects even when the edge record is identical.
pub(super) fn rerouted(before: &Value, after: &Value, enforce_locks: bool) -> Reply {
    let prior: HashMap<_, _> = array(&before["edges"]).iter().map(|e| (id(e), e)).collect();
    let mut changed = vec![];
    let mut remaining = HashSet::new();
    let locked = || reject("OBJECT_LOCKED", "该操作将移动固定连线");
    for e in array(&after["edges"]) {
        if let Some(old) = prior.get(id(e)) {
            remaining.insert(id(e));
            if g::route(before, old)? != g::route(after, e)? {
                if enforce_locks && old["locked"] == true {
                    return Err(locked());
                }
                changed.push(e["id"].clone());
            }
        }
    }
    if enforce_locks
        && prior
            .iter()
            .any(|(k, e)| e["locked"] == true && !remaining.contains(k))
    {
        return Err(locked());
    }
    Ok(Value::Array(changed))
}

pub(super) fn restrict_parts<'a>(scene: &mut Value, ids: impl Iterator<Item = &'a str>) {
    let allow: HashSet<_> = ids.collect();
    if let Some(parts) = scene["parts"].as_array_mut() {
        parts.retain(|p| allow.contains(id(p)))
    }
}

fn search_text<'a>(fields: impl IntoIterator<Item = &'a str>) -> String {
    let mut haystack = String::new();
    for value in fields {
        if !haystack.is_empty() {
            haystack.push(' ');
        }
        haystack.push_str(value);
    }
    haystack.to_lowercase()
}

// Only the static, shipped gallery belongs in this index. Build the next
// batch on demand and keep no paths, ports or per-shape JSON objects here.
fn stencil_matches(needle: &str, limit: usize) -> Vec<usize> {
    use std::sync::Mutex;
    static WORDS: Mutex<Vec<Box<str>>> = Mutex::new(Vec::new());
    let mut words = WORDS.lock().unwrap_or_else(|e| e.into_inner());
    let mut matches = Vec::with_capacity(limit);
    for i in 0.. {
        if i == words.len() {
            let page = g::labels(i);
            if array(&page).is_empty() {
                break;
            }
            words.extend(array(&page).iter().map(|row| {
                let ty = format!("core.lib-{}", text(&row[0]));
                let fields = [text(&row[1]), &ty, text(&row[2]), text(&row[3])];
                search_text(fields.into_iter().chain(text(&row[4]).split_whitespace()))
                    .into_boxed_str()
            }));
        }
        if words[i].contains(needle) {
            matches.push(i);
            if matches.len() == limit {
                break;
            }
        }
    }
    matches
}

fn brief(c: &Value) -> Value {
    let mut item = json!({});
    for key in ["type", "label", "kind", "sizeMm", "defaults", "ports"] {
        if let Some(value) = c.get(key) {
            item[key] = value.clone()
        }
    }
    if let Some(params) = c["definition"].get("parameters") {
        item["parameters"] = params.clone()
    }
    item
}

pub(super) fn query(catalog: &Value, query: &str) -> Value {
    const LIMIT: usize = 40;
    let needle = query.to_lowercase();
    let mut results: Vec<Value> = array(catalog)
        .iter()
        .filter(|c| {
            needle.is_empty()
                || search_text(
                    [&c["label"], &c["type"], &c["group"], &c["source"]]
                        .into_iter()
                        .chain(array(&c["tags"]))
                        .map(text),
                )
                .contains(&needle)
        })
        .take(LIMIT)
        .map(brief)
        .collect();
    let remaining = LIMIT - results.len();
    if remaining > 0 {
        if needle.is_empty() {
            results.extend(g::page(0, remaining).iter().map(brief));
        } else {
            for offset in stencil_matches(&needle, remaining) {
                results.extend(g::page(offset, 1).iter().map(brief));
            }
        }
    }
    Value::Array(results)
}

#[test]
fn queries_keep_plugin_precedence_gallery_order_and_cross_field_matches() {
    let plugin = json!({"type":"p/a","kind":"component","label":"菱形","tags":["Decision"],
        "definition":{"parameters":{"count":{"min":1}}}});
    let catalog = json!([plugin]);
    let empty = query(&catalog, "");
    assert_eq!(array(&empty).len(), 40);
    assert_eq!(empty[0]["parameters"]["count"]["min"], 1);
    assert_eq!(empty[1]["type"], "core.lib-diamond");
    assert_eq!(empty[39], brief(&g::page(38, 1)[0]));
    assert_eq!(array(&query(&catalog, "core.lib-")).len(), 40);
    let tags = query(&catalog, "DECISION");
    assert_eq!(tags[0], empty[0]);
    assert_eq!(tags[1], empty[1]);
    assert_eq!(
        query(&catalog, "菱形 CORE.LIB-DIAMOND 通用 基础图形 判断")[0],
        empty[1]
    );
    let last = query(&catalog, "upstairs core.lib-d-b825046450863365");
    assert_eq!(last[0]["type"], "core.lib-d-b825046450863365");
    assert_eq!(array(&last[0]["ports"]).len(), 4);
    assert_eq!(
        query(&json!([]), "upstairs core.lib-d-b825046450863365"),
        last
    );
    assert_eq!(query(&catalog, "unmatched-tag-test-000000"), json!([]));
}

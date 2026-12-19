//! Build an import candidate without mutating a page, its locks, or its history.
//! Coordinates are translated, never rescaled. Original object identities are
//! replaced only after the complete graph has passed normal document validation.
use super::{array, groups, id, keys, pages, project, text, validate_artboard};
use scidraw_geometry as g;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

type Result<T> = std::result::Result<T, String>;
type Point = [f64; 2];
const LIMIT: &str = "每次可组合 1 至 64 个子图。";
const INVALID: &str = "组合图参数无效，请检查图名、列数、间距和标签。";
const STALE: &str = "原画板或对象已变化，请重新选择。";
const SELECTION: &str = "请至少选择两个独立图形或编组，组内成员按一个子图处理。";

fn reason(err: Value) -> String {
    text(&err["message"]).to_owned()
}
fn mm(n: &Value) -> f64 {
    // Every artboard has been validated before use.
    n.as_f64().unwrap_or_default()
}

struct Options<'a> {
    name: &'a str,
    columns: usize,
    gap: f64,
    margin: f64,
    size: f64,
    labels: &'a str,
    grouped: bool,
}

impl<'a> Options<'a> {
    fn parse(spec: &'a Value) -> Result<Self> {
        keys(
            spec,
            "ids items columns gapMm marginMm size labels grouped name",
        )
        .map_err(reason)?;
        let name = spec.get("name").map_or("组合图", text).trim();
        let labels = spec.get("labels").map_or("lower", text);
        let columns = spec
            .get("columns")
            .map_or(Some(2.), Value::as_f64)
            .ok_or(INVALID)?;
        if name.is_empty()
            || !g::string(&json!(name), 200)
            || !matches!(labels, "lower" | "upper" | "number" | "none")
            || columns.fract() != 0.
            || !(1.0..=64.).contains(&columns)
        {
            return Err(INVALID.into());
        }
        let read = |key: &str, default, lo, hi| {
            spec.get(key)
                .map_or(Some(default), Value::as_f64)
                .filter(|n| (lo..=hi).contains(n))
                .ok_or(INVALID)
        };
        Ok(Self {
            name,
            columns: columns as usize,
            labels,
            gap: read("gapMm", 6., 0., 1000.)?,
            margin: read("marginMm", 5., 0., 1000.)?,
            size: read("size", 10., 3., 96.)?,
            grouped: spec
                .get("grouped")
                .map_or(Some(true), Value::as_bool)
                .ok_or(INVALID)?,
        })
    }

    fn label(&self, i: usize) -> String {
        match self.labels {
            "none" => String::new(),
            "number" => format!("({})", i + 1),
            _ => {
                // Continue z, aa, ab, ... within the 64-panel limit.
                let base = if self.labels == "upper" { b'A' } else { b'a' };
                let mut out = String::from("(");
                if i >= 26 {
                    out.push((base + (i / 26 - 1) as u8) as char);
                }
                out.push((base + (i % 26) as u8) as char);
                out.push(')');
                out
            }
        }
    }
}

#[derive(Default)]
struct Panel<'a> {
    origin: Point,
    size: Point,
    nodes: Vec<&'a Value>,
    edges: Vec<&'a Value>,
    groups: Vec<&'a Value>,
    order: Vec<&'a Value>,
}

impl Panel<'_> {
    // Include manual waypoints and reverse routes that protrude beyond the
    // node frames. The source is only consulted for its existing geometry.
    fn crop(&mut self, page: &Value) -> Result<()> {
        let mut min = [1000.0_f64; 2];
        let mut max = [0.0_f64; 2];
        let mut extend = |x: f64, y: f64| {
            min = [min[0].min(x), min[1].min(y)];
            max = [max[0].max(x), max[1].max(y)];
        };
        for n in &self.nodes {
            let f = &n["frameMm"];
            let (x, y) = (mm(&f["x"]), mm(&f["y"]));
            extend(x, y);
            extend(x + mm(&f["w"]), y + mm(&f["h"]));
        }
        for edge in &self.edges {
            let line = g::route(page, edge).map_err(reason)?;
            for p in array(&line) {
                extend(mm(&p[0]), mm(&p[1]));
            }
        }
        self.origin = min;
        self.size = [max[0] - min[0], max[1] - min[1]];
        Ok(())
    }
}

struct Sources<'a> {
    panels: Vec<Panel<'a>>,
    // Connections between two *separately* arranged items on one source.
    links: Vec<(&'a Value, usize, usize)>,
    warnings: Vec<String>,
}

fn ids(v: &Value) -> Result<Vec<&str>> {
    let mut seen = HashSet::new();
    let list = v
        .as_array()
        .filter(|v| !v.is_empty() && v.len() <= 1000)
        .ok_or(STALE)?;
    list.iter()
        .map(|key| {
            if !g::id(key) || !seen.insert(text(key)) {
                return Err(STALE.into());
            }
            Ok(text(key))
        })
        .collect()
}

// Use the same snapshot, path, port, group and route checks on sources and on
// the finished import candidate. Inactive pages have no document header.
fn validate(page: &Value) -> Result<()> {
    let mut board = json!({"format":"scidraw","schemaVersion":1,"documentId":"panels","revision":0,"title":"组合图"});
    for key in ["boards", "nodes", "edges", "order", "groups", "guides"] {
        if let Some(value) = page.get(key) {
            board[key] = value.clone();
        }
    }
    validate_artboard(board)
}

fn sheets<'a>(doc: &'a Value, selected: &Value) -> Result<Sources<'a>> {
    let selected = ids(selected)?;
    if selected.len() > 64 {
        return Err(LIMIT.into());
    }
    let active = id(&doc["boards"][0]);
    let mut book = HashMap::from([(active, doc)]);
    if let Some(pages) = doc.get("pages") {
        let mut current = false;
        for p in pages.as_array().ok_or(STALE)? {
            let key = id(p);
            if key == active {
                if current || p.get("content").is_some() {
                    return Err(STALE.into());
                }
                current = true;
            } else if !g::id(&p["id"])
                || id(&p["content"]["boards"][0]) != key
                || book.insert(key, &p["content"]).is_some()
            {
                return Err(STALE.into());
            }
        }
        if !current {
            return Err(STALE.into());
        }
    }
    let mut panels = Vec::new();
    let mut warnings = Vec::new();
    let mut count = (0, 0);
    for key in selected {
        let page = *book.get(key).ok_or(STALE)?;
        validate(page)?;
        let b = &page["boards"][0];
        let panel = Panel {
            origin: [0., 0.],
            size: [mm(&b["widthMm"]), mm(&b["heightMm"])],
            nodes: array(&page["nodes"]).iter().collect(),
            order: array(&page["order"]).iter().collect(),
            edges: array(&page["edges"]).iter().collect(),
            groups: array(&page["groups"]).iter().collect(),
        };
        count.0 += panel.nodes.len();
        count.1 += panel.edges.len();
        if count.0 > 1000 || count.1 > 3000 {
            return Err("组合图不能超过 1000 个图形或 3000 条连线。".into());
        }
        if panel.nodes.is_empty() {
            warnings.push(format!(
                "第 {} 张画板为空，已保留其尺寸。",
                panels.len() + 1
            ));
        }
        panels.push(panel);
    }
    Ok(Sources {
        panels,
        links: vec![],
        warnings,
    })
}

fn items<'a>(doc: &'a Value, selected: &Value) -> Result<Sources<'a>> {
    validate(doc)?;
    let groups = array(&doc["groups"]);
    let representatives: HashMap<_, _> = groups
        .iter()
        .map(|g| (id(g), text(&g["members"][0])))
        .collect();
    // The group forest has already been checked for cycles and missing IDs.
    let leaf = |mut key: &'a str| {
        while let Some(&member) = representatives.get(key) {
            key = member;
        }
        key
    };
    let selected = ids(selected)?;
    let edge_ids: HashSet<_> = array(&doc["edges"]).iter().map(id).collect();
    let mapped: Vec<_> = selected
        .into_iter()
        .filter(|key| !edge_ids.contains(key))
        .map(|key| representatives.get(key).map_or(key, |member| leaf(member)))
        .collect();
    if mapped.len() < 2 {
        return Err(SELECTION.into());
    }
    let units = groups::selection(doc, &json!(mapped)).map_err(reason)?;
    if units.len() < 2 {
        return Err(SELECTION.into());
    }
    if units.len() > 64 {
        return Err(LIMIT.into());
    }
    let mut owner = HashMap::new();
    let mut panels = Vec::new();
    for unit in units {
        let mut panel = Panel::default();
        for i in unit.nodes {
            let node = &doc["nodes"][i];
            owner.insert(id(node), panels.len());
            panel.nodes.push(node);
        }
        panels.push(panel);
    }
    for key in array(&doc["order"]) {
        if let Some(&i) = owner.get(text(key)) {
            panels[i].order.push(key);
        }
    }
    for group in groups {
        if let Some(&i) = owner.get(leaf(id(group))) {
            panels[i].groups.push(group);
        }
    }
    let mut links = Vec::new();
    let mut skipped = 0;
    for e in array(&doc["edges"]) {
        match (owner.get(text(&e["from"][0])), owner.get(text(&e["to"][0]))) {
            (Some(&a), Some(&b)) if a == b => panels[a].edges.push(e),
            (Some(&a), Some(&b)) => links.push((e, a, b)),
            (Some(_), None) | (None, Some(_)) => skipped += 1,
            _ => {}
        }
    }
    for panel in &mut panels {
        panel.crop(doc)?;
    }
    let mut warnings = vec![];
    if skipped > 0 {
        warnings.push(format!("已略过 {skipped} 条通向选区外的连线。"));
    }
    if !links.is_empty() {
        warnings.push(format!(
            "已按新位置调整 {} 条跨子图连线，请核对走向。",
            links.len()
        ));
    }
    Ok(Sources {
        panels,
        links,
        warnings,
    })
}

fn move_edge(edge: &Value, start: Point, end: Point) -> Value {
    let mut edge = edge.clone();
    let points = edge["points"].as_array_mut().expect("validated connector");
    let steps = points.len() + 1;
    for (i, p) in points.iter_mut().enumerate() {
        // The same offset at both ends translates every waypoint exactly.
        // For a cross-panel link, interpolate the two endpoint displacements.
        let t = (i + 1) as f64 / steps as f64;
        for axis in 0..2 {
            p[axis] = g::round(mm(&p[axis]) + start[axis] + (end[axis] - start[axis]) * t).into();
        }
    }
    edge
}

fn offsets(lengths: &mut [f64], options: &Options) -> Result<f64> {
    let mut cursor = options.margin;
    for width in lengths {
        let next = cursor + *width + options.gap;
        *width = cursor;
        cursor = next;
    }
    let size = g::round(cursor - options.gap + options.margin).max(10.);
    if size > 1000. {
        return Err("组合图宽度或高度超过 1000 mm，请减少子图或调整列数和间距。".into());
    }
    Ok(size)
}

/// Returns independent pages ready for the existing preview and import transaction.
pub fn compose(doc: &Value, spec: &Value) -> Result<Value> {
    let options = Options::parse(spec)?;
    let Sources {
        panels,
        links,
        mut warnings,
    } = if let Some(keys) = spec.get("items") {
        if let Some(list) = spec.get("ids") {
            if ids(list)? != [id(&doc["boards"][0])] {
                return Err(STALE.into());
            }
        }
        items(doc, keys)?
    } else {
        sheets(doc, &spec["ids"])?
    };
    let labels = options.labels != "none";
    let columns = options.columns.min(panels.len());
    let mut x = vec![0.0_f64; columns];
    let mut y = vec![0.0_f64; panels.len().div_ceil(columns)];
    let em = options.size * 25.4 / 72.;
    let label_h = g::round(em * 1.45);
    let header = if labels {
        label_h + g::round(em * 0.5)
    } else {
        0.
    };
    let label_width = |i| g::round(options.label(i).len() as f64 * em * 0.68);
    for (i, panel) in panels.iter().enumerate() {
        let (c, r) = (i % columns, i / columns);
        x[c] = x[c].max(panel.size[0]).max(label_width(i));
        y[r] = y[r].max(panel.size[1] + header);
    }
    let width = offsets(&mut x, &options)?;
    let height = offsets(&mut y, &options)?;
    let board = project::uid();
    let mut nodes = vec![];
    let mut edges = vec![];
    let mut groups = vec![];
    let mut order = vec![];
    let mut shifts = vec![];
    for (i, panel) in panels.iter().enumerate() {
        let (left, top) = (x[i % columns], y[i / columns]);
        let delta = [left - panel.origin[0], top + header - panel.origin[1]];
        shifts.push(delta);
        let children: HashSet<_> = panel
            .groups
            .iter()
            .flat_map(|g| array(&g["members"]).iter().map(text))
            .collect();
        let mut roots: Vec<_> = panel
            .nodes
            .iter()
            .chain(&panel.groups)
            .map(|n| id(n))
            .filter(|key| !children.contains(key))
            .map(str::to_owned)
            .collect();
        for &n in &panel.nodes {
            let mut copy = n.clone();
            copy["boardId"] = board.clone().into();
            let f = &mut copy["frameMm"];
            f["x"] = g::round(mm(&f["x"]) + delta[0]).into();
            f["y"] = g::round(mm(&f["y"]) + delta[1]).into();
            nodes.push(copy);
        }
        order.extend(panel.order.iter().copied().cloned());
        groups.extend(panel.groups.iter().copied().cloned());
        edges.extend(panel.edges.iter().map(|edge| move_edge(edge, delta, delta)));
        if labels {
            let key = project::uid();
            let label = options.label(i);
            nodes.push(json!({
                "id":key,"boardId":board,"parentId":null,"type":"core.text","name":label,
                "params":{"text":label},"frameMm":{"x":g::round(left),"y":g::round(top),"w":label_width(i),"h":label_h},
                "locks":{"position":false,"style":false,"params":false},"styleRef":"paper","rotationDeg":0,
                "overrides":{"size":options.size,"weight":700,"ink":"#202B39"}
            }));
            order.push(json!(key));
            roots.push(key);
        }
        if options.grouped && roots.len() > 1 {
            groups.push(json!({"id":project::uid(),"members":roots}));
        }
    }
    if nodes.len() > 1000 {
        return Err("计入子图标签后超过 1000 个图形，请减少子图或关闭标签。".into());
    }
    let link_start = edges.len();
    for (e, a, b) in links {
        edges.push(move_edge(e, shifts[a], shifts[b]));
    }
    let mut content = json!({
        "boards":[{"id":board,"profile":"imported","widthMm":width,"heightMm":height}]
    });
    content["nodes"] = Value::Array(nodes);
    content["edges"] = Value::Array(edges);
    content["order"] = Value::Array(order);
    content["groups"] = Value::Array(groups);
    // An interpolated bend can land on a newly adjacent panel. Preserve
    // user-set waypoints whenever possible, and disclose any rerouting.
    if let Err(error) = validate(&content) {
        let mut changed = 0;
        for i in link_start..array(&content["edges"]).len() {
            let edge = &content["edges"][i];
            if edge["routing"] != "manual" || g::route(&content, edge).is_ok() {
                continue;
            }
            // A cropped-away margin can leave waypoints outside the new page.
            // Bring these just inside the paper before trying automatic routing.
            for p in content["edges"][i]["points"]
                .as_array_mut()
                .expect("validated connector")
            {
                for (k, max) in [width, height].into_iter().enumerate() {
                    let value = mm(&p[k]);
                    if !(0.0..=max).contains(&value) {
                        p[k] = g::round(value.clamp(1., max - 1.)).into();
                    }
                }
            }
            if g::route(&content, &content["edges"][i]).is_err() {
                content["edges"][i]["routing"] = "auto".into();
                content["edges"][i]["points"] = json!([]);
                changed += 1;
            }
        }
        if link_start == array(&content["edges"]).len() {
            return Err(error);
        }
        validate(&content)?;
        if changed > 0 {
            warnings.push(format!(
                "{changed} 条跨子图连线的原折点无法保留，已改为自动布线。"
            ));
        }
    }
    let mut result = json!({"pages":[{"name":options.name}],"warnings":warnings});
    result["pages"][0]["content"] = pages::copied_page(content, &board);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Engine, Services};
    use scidraw_storage::{decode, encode};

    struct Host;
    impl Services for Host {
        fn check(&self, _: &Value) -> Value {
            json!([])
        }
        fn journal(&self, _: &Value) -> bool {
            true
        }
    }

    fn ok(e: &mut Engine<Host>, mut msg: Value) {
        msg["revision"] = e.revision().into();
        let result = e.call(msg);
        assert_eq!(result["status"], "ok", "{result}");
    }

    fn diagram() -> Value {
        let catalog = g::catalog(&json!([])).unwrap();
        let shape = |kind: &str, key: &str, x: u32, y: u32| {
            let def = array(&catalog)
                .iter()
                .find(|c| c["type"] == kind)
                .or_else(|| g::get(kind))
                .unwrap();
            g::make_node(def, &json!([x, y]), &json!({}), key, "paper").unwrap()
        };
        let mut doc = json!({
            "format":"scidraw","schemaVersion":1,"documentId":"d","revision":1,"title":"原始图",
            "boards":[{"id":"paper","widthMm":175,"heightMm":112,"profile":"paper"}],
            "nodes":[shape("core.block","left",10,20),shape("core.block","right",65,20),
                shape("core.math","formula",10,41),shape("core.vector","path",25,75),shape("core.text","note",108,60)],
            "edges":[{"id":"wire","from":["left","out"],"to":["right","in"],"locked":true,
                "color":"#117755","points":[[44,10],[55,10]],"routing":"manual"}],
            "order":["right","note","left","formula","path"],
            "groups":[{"id":"outer","members":["formula","inner"]},{"id":"inner","members":["left","right"]}]
        });
        doc["nodes"][0]["locks"]["position"] = true.into();
        doc["nodes"][2]["params"] = json!({
            "text":"x","tex":{"engine":"MathJax 3.2.2","width":620,"height":525,"baseline":500,
            "paths":[],"labels":[{"text":"x","x":0,"y":500,"size":900}]}
        });
        doc
    }

    fn book() -> Value {
        let mut doc = diagram();
        let snap = decode(include_bytes!(
            "../../../resources/examples/geology.scidraw"
        ))
        .unwrap();
        let boards = &snap["boards"];
        let sheet = json!({"boards":boards,"nodes":snap["nodes"],"edges":snap["edges"],"order":snap["order"]});
        doc["pages"] = json!([
            {"id":"paper","name":"原图"},
            {"id":boards[0]["id"],"name":"地学","content":sheet}
        ]);
        doc
    }

    #[test]
    fn compose_in_user_order_keeps_physical_geometry_and_imports_as_one_edit() {
        let mut editor = Engine::new(Host);
        ok(&mut editor, json!({"action":"init"}));
        ok(&mut editor, json!({"action":"open","doc":book()}));
        let original = editor.call(json!({"action":"doc"}));
        let source = &original["pages"][1]["content"];
        let spec = json!({"name":"组合验证","ids":[source["boards"][0]["id"],"paper"],"columns":2,
            "marginMm":5,"gapMm":6,"size":10,"grouped":true,"labels":"lower"});
        let result = compose(&original, &spec).unwrap();
        assert_eq!(editor.call(json!({"action":"doc"})), original);
        let sheet = &result["pages"][0]["content"];
        assert_eq!(result["pages"][0]["name"], "组合验证");
        let before = mm(&source["boards"][0]["widthMm"]);
        assert_eq!(mm(&sheet["boards"][0]["widthMm"]), before + 175. + 6. + 10.);
        assert_eq!(sheet["nodes"][2]["params"]["text"], "(a)");
        assert_eq!(sheet["nodes"][8]["params"]["text"], "(b)");
        assert_eq!(sheet["nodes"][2]["overrides"]["size"], 10.);
        let first = &sheet["nodes"][0];
        assert_eq!(first["snapshot"], source["nodes"][0]["snapshot"]);
        assert_ne!(first["id"], source["nodes"][0]["id"]);
        assert_eq!(
            first["snapshotRef"],
            format!("snapshots/{}.json", id(first))
        );
        assert_eq!(sheet["nodes"][3]["locks"]["position"], true);
        assert_eq!(sheet["nodes"][5]["params"], original["nodes"][2]["params"]);
        assert_eq!(sheet["nodes"][6]["params"], original["nodes"][3]["params"]);
        assert_eq!(sheet["order"][3], sheet["nodes"][4]["id"]);
        let e = &sheet["edges"][1];
        assert_eq!(e["locked"], true);
        assert_eq!(e["routing"], "manual");
        assert_eq!(e["color"], "#117755");
        assert_eq!(mm(&e["points"][0][0]), 44. + before + 11.);
        assert_eq!(e["from"][0], sheet["nodes"][3]["id"]);
        assert_eq!(array(&sheet["groups"]).len(), 4);
        assert!(array(&sheet["groups"][3]["members"]).contains(&sheet["groups"][1]["id"]));
        ok(
            &mut editor,
            json!({"action":"page","kind":"import","sheets":result["pages"]}),
        );
        let saved = editor.call(json!({"action":"doc"}));
        assert_eq!(array(&saved["pages"]).len(), 3);
        assert_ne!(saved["nodes"][0]["id"], first["id"]);
        let restored = decode(&encode(&saved).unwrap()).unwrap();
        assert_eq!(restored["nodes"][0]["snapshot"], first["snapshot"]);
        ok(&mut editor, json!({"action":"undo"}));
        let mut undone = editor.call(json!({"action":"doc"}));
        undone["revision"] = original["revision"].clone();
        assert_eq!(undone, original);
        ok(&mut editor, json!({"action":"redo"}));
        let mut redone = editor.call(json!({"action":"doc"}));
        redone["revision"] = saved["revision"].clone();
        assert_eq!(redone, saved);
    }

    #[test]
    fn selected_roots_are_cropped_once_with_nested_groups_and_manual_waypoints() {
        let doc = diagram();
        let result=compose(&doc,&json!({"items":["path","right","left","formula"],"columns":1,"marginMm":4,"gapMm":6,"labels":"none","grouped":false})).unwrap();
        let sheet = &result["pages"][0]["content"];
        let nodes = &sheet["nodes"];
        assert_eq!(array(nodes).len(), 4);
        assert_eq!(nodes[0]["type"], "core.vector");
        assert_eq!(mm(&nodes[0]["frameMm"]["x"]), 4.);
        assert_eq!(mm(&nodes[0]["frameMm"]["y"]), 4.);
        assert_eq!(array(&sheet["groups"]).len(), 2);
        assert_eq!(sheet["groups"][0]["members"][1], sheet["groups"][1]["id"]);
        assert_eq!(sheet["edges"][0]["from"][0], nodes[1]["id"]);
        assert_eq!(mm(&sheet["edges"][0]["points"][0][0]), 38.);
        assert_eq!(
            mm(&sheet["edges"][0]["points"][0][1]),
            4. + mm(&nodes[0]["frameMm"]["h"]) + 6.
        );
        assert_eq!(mm(&sheet["boards"][0]["widthMm"]), 88.);
        let grouped = compose(
            &doc,
            &json!({"ids":["paper"],"items":["outer","note","path"],"labels":"upper"}),
        )
        .unwrap();
        let sheet = &grouped["pages"][0]["content"];
        assert_eq!(sheet["nodes"][3]["name"], "(A)");
        assert_eq!(sheet["nodes"][7]["name"], "(C)");
        assert_eq!(array(&sheet["groups"]).len(), 5);
        assert!(mm(&sheet["nodes"][7]["frameMm"]["y"]) > mm(&sheet["nodes"][5]["frameMm"]["y"]));
    }

    #[test]
    fn displaced_cross_panel_bends_are_retained_except_when_obstructed() {
        let mut doc = diagram();
        doc["groups"] = json!([]);
        let cropped = compose(
            &doc,
            &json!({"items":["left","right"],"marginMm":0,"labels":"none"}),
        )
        .unwrap();
        let edge = &cropped["pages"][0]["content"]["edges"][0];
        assert_eq!(edge["routing"], "manual");
        assert_eq!(array(&edge["points"]).len(), 2);
        doc["edges"][0]["points"] = json!([[47, 26]]);
        let blocked = compose(
            &doc,
            &json!({"items":["left","path","right"],"columns":3,"labels":"none"}),
        )
        .unwrap();
        let edge = &blocked["pages"][0]["content"]["edges"][0];
        assert_eq!(edge["routing"], "auto");
        assert_eq!(edge["points"], json!([]));
        assert!(array(&blocked["warnings"])
            .iter()
            .any(|w| text(w).contains("自动布线")));
        assert_eq!(doc["edges"][0]["points"], json!([[47, 26]]));
    }

    #[test]
    fn separate_items_keep_links_and_omit_unselected_neighbours() {
        let mut doc = diagram();
        doc["groups"] = json!([]);
        doc["edges"][0]["points"] = json!([]);
        doc["edges"][0]["routing"] = "auto".into();
        let linked = compose(
            &doc,
            &json!({"items":["left","wire","right"],"labels":"number"}),
        )
        .unwrap();
        let sheet = &linked["pages"][0]["content"];
        assert_eq!(sheet["nodes"][1]["name"], "(1)");
        assert_eq!(sheet["nodes"][3]["name"], "(2)");
        assert_eq!(sheet["edges"][0]["from"][0], sheet["nodes"][0]["id"]);
        assert_eq!(sheet["edges"][0]["to"][0], sheet["nodes"][2]["id"]);
        assert!(!array(&linked["warnings"]).is_empty());
        let partial = compose(&doc, &json!({"items":["left","note"]})).unwrap();
        assert_eq!(partial["pages"][0]["content"]["edges"], json!([]));
        assert!(!array(&partial["warnings"]).is_empty());
    }

    #[test]
    fn bad_options_source_references_and_budgets_fail_without_mutation() {
        let doc = diagram();
        let original = doc.clone();
        for spec in [
            json!({}),
            json!({"ids":[]}),
            json!({"ids":["missing"]}),
            json!({"ids":["paper","paper"]}),
            json!({"ids":["paper"],"columns":0}),
            json!({"ids":["paper"],"columns":1.5}),
            json!({"ids":["paper"],"labels":"html"}),
            json!({"ids":["paper"],"grouped":"yes"}),
            json!({"ids":["paper"],"gapMm":-1}),
            json!({"ids":["paper"],"size":2}),
            json!({"ids":["paper"],"marginMm":500}),
            json!({"ids":["paper"],"hidden":true}),
            json!({"items":["left","right"]}),
            json!({"items":["missing","note"]}),
            json!({"ids":["missing"],"items":["path","note"]}),
            json!({"items":["path","path"]}),
        ] {
            assert!(compose(&doc, &spec).is_err(), "{spec}");
        }
        assert_eq!(original, doc);
        let mut malformed = doc;
        malformed["groups"][0]["members"][1] = "outer".into();
        assert!(compose(&malformed, &json!({"items":["outer","note"]})).is_err());
        let defaults = json!({});
        let o = Options::parse(&defaults).unwrap();
        assert_eq!(o.label(25), "(z)");
        assert_eq!(o.label(26), "(aa)");
    }
}

//! Group membership is a forest over the current artboard. Geometry remains
//! in board coordinates, so grouping never rewrites paths or the paint order.
use super::*;
use project::uid;
use scidraw_geometry as g;

pub(super) fn validate(doc: &Value) -> Reply<()> {
    let Some(value) = doc.get("groups") else {
        return Ok(());
    };
    let groups = value.as_array().ok_or_else(|| invalid("编组列表无效"))?;
    let nodes = array(&doc["nodes"]);
    if groups.len() > nodes.len().saturating_sub(1) {
        return Err(invalid("编组数超过画板限制"));
    }
    let mut occupied: HashSet<&str> = all(doc).map(id).collect();
    occupied.insert(id(&doc["boards"][0]));
    let mut members: HashSet<&str> = nodes.iter().map(id).collect();
    for group in groups {
        keys(group, "id members")?;
        if !g::id(&group["id"]) || !occupied.insert(id(group)) {
            return Err(invalid("编组标识重复或无效"));
        }
        members.insert(id(group));
    }
    let parent = parents(doc);
    let mut count = 0;
    for group in groups {
        let list = &group["members"];
        if !strings(list, nodes.len()) || array(list).len() < 2 {
            return Err(invalid("每个编组须有至少两个成员"));
        }
        for child in array(list) {
            if !members.contains(text(child)) {
                return Err(invalid("编组中包含不存在的图形或子组"));
            }
            count += 1;
        }
    }
    if count != parent.len() {
        return Err(invalid("同一对象不能重复编组"));
    }
    // Walk towards the root without recursion, including for untrusted files.
    let mut checked = HashSet::new();
    for group in groups {
        let mut key = id(group);
        let mut path = HashSet::new();
        while !checked.contains(key) {
            if !path.insert(key) {
                return Err(invalid("编组不能嵌套自身"));
            }
            let Some(next) = parent.get(key) else { break };
            key = next;
        }
        checked.extend(path);
    }
    Ok(())
}

fn parents(doc: &Value) -> HashMap<&str, &str> {
    array(&doc["groups"])
        .iter()
        .flat_map(|group| {
            array(&group["members"])
                .iter()
                .map(move |child| (text(child), id(group)))
        })
        .collect()
}

/// Each root group behaves as a single object in layout operations.
pub(super) struct Unit {
    pub key: String,
    pub nodes: Vec<usize>,
}

pub(super) fn selection(doc: &Value, ids: &Value) -> Reply<Vec<Unit>> {
    if !strings(ids, 1000) || array(ids).is_empty() {
        return Err(invalid("请先选择图形"));
    }
    let parent = parents(doc);
    let mut lookup = HashMap::new();
    let mut clusters: HashMap<&str, Vec<usize>> = HashMap::new();
    for (idx, node) in array(&doc["nodes"]).iter().enumerate() {
        let mut root = id(node);
        while let Some(next) = parent.get(root) {
            root = next;
        }
        lookup.insert(id(node), root);
        clusters.entry(root).or_default().push(idx);
    }
    let mut result = vec![];
    for key in array(ids) {
        let root = *lookup
            .get(text(key))
            .ok_or_else(|| invalid("选中的图形已不存在"))?;
        if let Some(nodes) = clusters.remove(root) {
            result.push(Unit {
                key: root.to_string(),
                nodes,
            });
        }
    }
    Ok(result)
}

fn replace(doc: &mut Value, list: Vec<Value>) {
    if list.is_empty() {
        if let Some(map) = doc.as_object_mut() {
            map.remove("groups");
        }
    } else {
        doc["groups"] = list.into();
    }
}

pub(super) fn change(doc: &mut Value, op: &Value) -> Reply<()> {
    keys(op, "op ids")?;
    let targets = selection(doc, &op["ids"])?;
    let mut groups = array(&doc["groups"]).to_vec();
    if op["op"] == "group.create" {
        if targets.len() < 2 {
            return Err(invalid("请至少选择两个图形或组"));
        }
        let members: Vec<_> = targets.into_iter().map(|u| u.key).collect();
        groups.push(json!({"id":uid(),"members":members}));
    } else {
        let selected: HashSet<_> = targets.into_iter().map(|u| u.key).collect();
        let old = groups.len();
        groups.retain(|group| !selected.contains(id(group)));
        if old == groups.len() {
            return Err(invalid("选区中没有可拆分的组"));
        }
    }
    replace(doc, groups);
    Ok(())
}

/// After a child is removed, dissolve each single-child ancestor one level
/// at a time, promoting its surviving child to keep nested groups intact.
pub(super) fn remove_member(doc: &mut Value, key: &str) {
    let Some(groups) = doc.get_mut("groups").and_then(Value::as_array_mut) else {
        return;
    };
    let mut replacement: Option<Value> = None;
    let mut removed = key.to_owned();
    while let Some(i) = groups
        .iter()
        .position(|g| array(&g["members"]).iter().any(|k| k == &removed))
    {
        let list = groups[i]["members"].as_array_mut().unwrap();
        if let Some(child) = replacement {
            for member in list.iter_mut().filter(|v| **v == removed) {
                *member = child.clone();
            }
            break;
        }
        list.retain(|v| v != &removed);
        if list.len() >= 2 {
            break;
        }
        replacement = list.pop();
        removed = id(&groups.remove(i)).to_owned();
    }
    if groups.is_empty() {
        doc.as_object_mut().unwrap().remove("groups");
    }
}

/// Duplicate the selected forest and its internal edges atomically, including
/// detached snapshots. No path may refer to a snapshot of the original node.
pub(super) fn duplicate(doc: &mut Value, ids: &Value) -> Reply<Vec<String>> {
    let targets = selection(doc, ids)?;
    let parents = parents(doc);
    let mut names = HashMap::new();
    let mut selected = Vec::new();
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut groups = Vec::new();
    let mut right = 0_f64;
    let mut bottom = 0_f64;
    let mut left = f64::MAX;
    let mut top = f64::MAX;
    for i in targets.iter().flat_map(|t| &t.nodes) {
        let n = &doc["nodes"][*i];
        let mut key = id(n);
        names.insert(key, uid());
        while let Some(p) = parents.get(key) {
            key = p;
            if names.contains_key(key) {
                break;
            }
            names.insert(key, uid());
        }
        let f = &n["frameMm"];
        let [x, y, w, h] = ["x", "y", "w", "h"].map(|field| f[field].as_f64().unwrap_or(0.));
        left = left.min(x);
        top = top.min(y);
        right = right.max(x + w);
        bottom = bottom.max(y + h);
    }
    for node in array(&doc["nodes"]) {
        let Some(key) = names.get(id(node)) else {
            continue;
        };
        let mut copy = node.clone();
        copy["id"] = key.clone().into();
        if copy.get("snapshot").is_some() {
            copy["snapshotRef"] = format!("snapshots/{key}.json").into();
        }
        selected.push(key.clone());
        nodes.push(copy);
    }
    for e in array(&doc["edges"]) {
        let (Some(a), Some(b)) = (names.get(text(&e["from"][0])), names.get(text(&e["to"][0])))
        else {
            continue;
        };
        let mut copy = e.clone();
        copy["id"] = uid().into();
        copy["from"][0] = a.clone().into();
        copy["to"][0] = b.clone().into();
        for point in array(&e["points"]) {
            let x = point[0].as_f64().unwrap_or_default();
            let y = point[1].as_f64().unwrap_or_default();
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
        }
        edges.push(copy);
    }
    for group in array(&doc["groups"]) {
        let Some(key) = names.get(id(group)) else {
            continue;
        };
        let members: Vec<_> = array(&group["members"])
            .iter()
            .map(|v| &names[text(v)])
            .collect();
        groups.push(json!({"id":key,"members":members}));
    }
    let order: Vec<_> = array(&doc["order"])
        .iter()
        .filter_map(|v| names.get(text(v)).cloned().map(Value::String))
        .collect();
    let old_nodes = array(&doc["nodes"]).len();
    let old_edges = array(&doc["edges"]).len();
    doc["order"].as_array_mut().unwrap().extend(order);
    doc["nodes"].as_array_mut().unwrap().extend(nodes);
    doc["edges"].as_array_mut().unwrap().extend(edges);
    if !groups.is_empty() {
        let mut all = array(&doc["groups"]).to_vec();
        all.extend(groups);
        replace(doc, all);
    }
    // A small diagonal offset can cover the original connection ports. Try
    // nearby horizontal or vertical slots before reporting a blocked route.
    let board = &doc["boards"][0];
    let right_free = (board["widthMm"].as_f64().unwrap_or_default() - right).max(0.);
    let bottom_free = (board["heightMm"].as_f64().unwrap_or_default() - bottom).max(0.);
    let step = |before: f64, after: f64| {
        if after >= 3. || after >= before {
            after.min(3.)
        } else {
            -before.min(3.)
        }
    };
    let mut slots = vec![
        (0., bottom_free.min(bottom - top + 3.)),
        (0., -top.min(bottom - top + 3.)),
        (right_free.min(right - left + 3.), 0.),
        (-left.min(right - left + 3.), 0.),
    ];
    slots.sort_by(|(x, y), (u, v)| (u.abs() + v.abs()).total_cmp(&(x.abs() + y.abs())));
    slots.insert(0, (step(left, right_free), step(top, bottom_free)));
    let mut previous = (0., 0.);
    for (dx, dy) in slots {
        if dx == 0. && dy == 0. {
            continue;
        }
        let shift = |field: &mut Value, delta: f64| {
            *field = g::round(field.as_f64().unwrap_or_default() + delta).into();
        };
        for node in &mut doc["nodes"].as_array_mut().unwrap()[old_nodes..] {
            shift(&mut node["frameMm"]["x"], dx - previous.0);
            shift(&mut node["frameMm"]["y"], dy - previous.1);
        }
        for edge in &mut doc["edges"].as_array_mut().unwrap()[old_edges..] {
            for point in edge["points"].as_array_mut().unwrap() {
                shift(&mut point[0], dx - previous.0);
                shift(&mut point[1], dy - previous.1);
            }
        }
        if g::board_routes(doc).is_ok() {
            break;
        }
        previous = (dx, dy);
    }
    Ok(selected)
}

/// Move complete root groups while preserving the relative order of all
/// selected and unselected members. Array order is the canonical paint order.
pub(super) fn reorder(doc: &mut Value, op: &Value) -> Reply<()> {
    keys(op, "op ids kind")?;
    let units = selection(doc, &op["ids"])?;
    let mut targets = HashSet::new();
    for i in units.iter().flat_map(|unit| &unit.nodes) {
        let n = &doc["nodes"][*i];
        if n["locks"]["position"] == true {
            return Err(reject("OBJECT_LOCKED", "请先解锁所选图形"));
        }
        targets.insert(id(n).to_owned());
    }
    let selected = |v: &Value| targets.contains(text(v));
    let order = doc["order"].as_array_mut().unwrap();
    match text(&op["kind"]) {
        "front" => order.sort_by_key(selected),
        "back" => order.sort_by_key(|v| !selected(v)),
        "raise" => {
            for i in (1..order.len()).rev() {
                if selected(&order[i - 1]) && !selected(&order[i]) {
                    order.swap(i - 1, i);
                }
            }
        }
        "lower" => {
            for i in 1..order.len() {
                if !selected(&order[i - 1]) && selected(&order[i]) {
                    order.swap(i - 1, i);
                }
            }
        }
        _ => return Err(invalid("未知的图层顺序")),
    }
    Ok(())
}

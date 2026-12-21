//! Layout for newly constructed chains. Existing positions and explicit bends
//! are never rewritten. An unsatisfied constraint rejects the entire batch.
use super::*;
use scidraw_geometry::round;

fn blocked(message: &str) -> Value {
    reject("LAYOUT_BLOCKED", message)
}
fn mm(v: &Value) -> Reply<f64> {
    v.as_f64().ok_or_else(|| blocked("画板或对象尺寸无效"))
}

/// Compute longest-path depth once per target. Keep the request order for
/// spacing the members of each column independently of graph traversal.
fn levels(targets: &[&str], edges: &[Value]) -> Reply<Vec<usize>> {
    let index: HashMap<_, _> = targets
        .iter()
        .copied()
        .enumerate()
        .map(|(i, id)| (id, i))
        .collect();
    let mut outgoing = vec![vec![]; targets.len()];
    let mut degree = vec![0usize; targets.len()];
    for edge in edges {
        if let (Some(&from), Some(&to)) = (
            index.get(text(&edge["from"][0])),
            index.get(text(&edge["to"][0])),
        ) {
            outgoing[from].push(to);
            degree[to] += 1;
        }
    }
    let mut queue: VecDeque<_> = (0..targets.len()).filter(|&i| degree[i] == 0).collect();
    let mut depth = vec![0; targets.len()];
    while let Some(parent) = queue.pop_front() {
        for &child in &outgoing[parent] {
            depth[child] = depth[child].max(depth[parent] + 1);
            degree[child] -= 1;
            if degree[child] == 0 {
                queue.push_back(child)
            }
        }
    }
    if degree.iter().any(|d| *d > 0) {
        return Err(blocked("存在环路，无法排列"));
    }
    Ok(depth)
}

pub(super) fn reflow(
    doc: &mut Value,
    op: &Value,
    bindings: &BTreeMap<String, String>,
    created: &[String],
) -> Reply<()> {
    keys(op, "op targetIds direction sameColumn preserveManual")?;
    let valid = "需要有效目标并保留手工折点";
    if !strings(&op["targetIds"], 1000)
        || array(&op["targetIds"]).is_empty()
        || op["preserveManual"] != true
    {
        return Err(invalid(valid));
    }
    let resolve = |k: &Value| {
        bindings
            .get(text(k))
            .cloned()
            .unwrap_or_else(|| text(k).to_owned())
    };
    let names: Vec<_> = array(&op["targetIds"]).iter().map(resolve).collect();
    let targets: Vec<_> = names.iter().map(String::as_str).collect();
    let indices: HashMap<_, _> = array(&doc["nodes"])
        .iter()
        .enumerate()
        .map(|(i, n)| (id(n).to_owned(), i))
        .collect();
    if targets.iter().any(|k| !indices.contains_key(*k)) {
        return Err(invalid(valid));
    }
    if op.get("direction").is_some_and(|v| v != "right") {
        return Err(invalid("当前仅支持向右排列"));
    }
    let unique: HashSet<_> = targets.iter().copied().collect();
    if unique.len() != targets.len() {
        return Err(invalid("排版目标重复"));
    }
    let rows = array(&op["sameColumn"]);
    if op.get("sameColumn").is_some_and(|v| !v.is_array())
        || rows.len() > 1000
        || rows.iter().any(|row| {
            !strings(row, 1000)
                || array(row).len() < 2
                || array(row)
                    .iter()
                    .any(|v| !unique.contains(resolve(v).as_str()))
        })
    {
        return Err(invalid("同列对象不在目标内"));
    }
    let new_ids: HashSet<_> = created.iter().map(String::as_str).collect();
    if unique.is_subset(&new_ids) {
        let depth = levels(&targets, array(&doc["edges"]))?;
        let count = depth.iter().max().copied().unwrap_or_default() + 1;
        let b = &doc["boards"][0];
        let width = mm(&b["widthMm"])?;
        let height = mm(&b["heightMm"])?;
        let mut columns = vec![vec![]; count];
        for (name, level) in targets.iter().zip(depth) {
            columns[level].push(indices[*name]);
        }
        for (j, column) in columns.iter().enumerate() {
            for (i, &index) in column.iter().enumerate() {
                let f = &mut doc["nodes"][index]["frameMm"];
                let w = mm(&f["w"])?;
                let h = mm(&f["h"])?;
                if w + 4. > width / count as f64 || h + 4. > height / column.len() as f64 {
                    return Err(blocked("画板空间不足"));
                }
                f["x"] = round((j as f64 + 0.5) * width / count as f64 - w / 2.).into();
                f["y"] = round((i as f64 + 0.5) * height / column.len() as f64 - h / 2.).into();
            }
        }
    }
    for row in rows {
        let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
        for key in array(row) {
            let f = &doc["nodes"][indices[&resolve(key)]]["frameMm"];
            let center = mm(&f["x"])? + mm(&f["w"])? / 2.;
            left = left.min(center);
            right = right.max(center);
        }
        if right - left > 0.00101 {
            return Err(blocked("无法满足同列约束，请调整目标或画板"));
        }
    }
    Ok(())
}

// Interactive layout acts on existing shapes. It is separate from the bounded
// layout.reflow command available to external clients creating a new chain.
use groups::Unit;

#[derive(Clone, Copy)]
struct BoxMm {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
impl BoxMm {
    fn read(node: &Value) -> Reply<Self> {
        let f = &node["frameMm"];
        let rect = Self {
            x: mm(&f["x"])?,
            y: mm(&f["y"])?,
            w: mm(&f["w"])?,
            h: mm(&f["h"])?,
        };
        if rect.w <= 0. || rect.h <= 0. {
            return Err(blocked("对象尺寸无效"));
        }
        Ok(rect)
    }
    fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self {
            x,
            y,
            w: (self.x + self.w).max(other.x + other.w) - x,
            h: (self.y + self.h).max(other.y + other.h) - y,
        }
    }
}
fn bounds(doc: &Value, unit: &Unit, include_labels: bool) -> Reply<BoxMm> {
    let mut nodes = unit.nodes.iter().map(|i| {
        let node = &doc["nodes"][*i];
        let mut rect = BoxMm::read(node)?;
        // The sampling strip has annotations above and below its control box.
        // Allow for their baselines in auto layout, while alignment and scale
        // still use the same frame as the inspector and drag handles.
        if include_labels && node["type"] == "core.strip" {
            for part in array(&scidraw_geometry::node_parts(node)?) {
                if part["kind"] == "text" {
                    let font = mm(&part["size"])?;
                    rect = rect.union(BoxMm {
                        x: rect.x,
                        y: mm(&part["y"])? - font,
                        w: rect.w,
                        h: font * 1.3,
                    });
                }
            }
        }
        let [x, y, w, h] = scidraw_geometry::transform::bounds(
            scidraw_geometry::transform::matrix(node),
            [rect.x, rect.y, rect.w, rect.h],
        );
        Ok::<_, Value>(BoxMm { x, y, w, h })
    });
    let first = nodes.next().ok_or_else(|| invalid("编组为空"))??;
    nodes.try_fold(first, |rect, n| Ok(rect.union(n?)))
}

/// A single map per root keeps the spacing of nested members and their
/// interior hand-routed bends. Exterior connection endpoints reroute as usual.
#[derive(Clone, Copy, PartialEq)]
struct Map {
    sx: f64,
    sy: f64,
    tx: f64,
    ty: f64,
}
impl Map {
    fn translation(tx: f64, ty: f64) -> Self {
        Self {
            sx: 1.,
            sy: 1.,
            tx,
            ty,
        }
    }
    fn between(old: BoxMm, new: BoxMm) -> Self {
        let sx = new.w / old.w;
        let sy = new.h / old.h;
        Self {
            sx,
            sy,
            tx: new.x - sx * old.x,
            ty: new.y - sy * old.y,
        }
    }
    fn point(self, x: f64, y: f64) -> [f64; 2] {
        [round(x * self.sx + self.tx), round(y * self.sy + self.ty)]
    }
    fn apply(self, node: &mut Value, scale_text: bool) -> Reply<()> {
        if self == Self::translation(0., 0.) {
            return Ok(());
        }
        if node["locks"]["position"] == true {
            return Err(reject("OBJECT_LOCKED", "选区内有固定对象，请先解锁"));
        }
        let old = BoxMm::read(node)?;
        let [x, y] = self.point(old.x, old.y);
        let size_changed = self.sx != 1. || self.sy != 1.;
        if size_changed && node.get("snapshot").is_some() {
            return Err(blocked("插件组件的尺寸由插件定义，请移出缩放选区"));
        }
        let f = &mut node["frameMm"];
        f["x"] = x.into();
        f["y"] = y.into();
        if size_changed {
            f["w"] = round(old.w * self.sx).into();
            f["h"] = round(old.h * self.sy).into();
        }
        if scale_text
            && node["locks"]["style"] != true
            && (node["type"] == "core.strip"
                || (node["type"] == "core.photo"
                    && (!node["params"]["scale"].is_null()
                        || !node["params"]["inset"].is_null()
                        || !array(&node["params"]["marks"]).is_empty()))
                || node["params"].get("text").is_some()
                || node["params"].get("title").is_some())
        {
            let default_size = if node["type"] == "core.photo" {
                8.5
            } else {
                8.
            };
            let size = round(node["overrides"]["size"].as_f64().unwrap_or(default_size) * self.sx);
            if !(3.0..=96.).contains(&size) {
                return Err(blocked("缩放后字号超出 3 到 96 pt"));
            }
            node["overrides"]["size"] = size.into();
        }
        Ok(())
    }
}
fn transform(doc: &mut Value, units: &[Unit], maps: &[Map], scale_text: bool) -> Reply<()> {
    let mut by_id = HashMap::new();
    for (unit, map) in units.iter().zip(maps) {
        for &index in &unit.nodes {
            let node = &mut doc["nodes"][index];
            map.apply(node, scale_text)?;
            by_id.insert(id(node).to_owned(), *map);
        }
    }
    for edge in doc["edges"].as_array_mut().unwrap() {
        let Some(&change) = by_id.get(text(&edge["from"][0])) else {
            continue;
        };
        if change == Map::translation(0., 0.) || by_id.get(text(&edge["to"][0])) != Some(&change) {
            continue;
        }
        for point in edge["points"].as_array_mut().unwrap() {
            *point = json!(change.point(mm(&point[0])?, mm(&point[1])?));
        }
    }
    Ok(())
}

pub(super) fn move_group(doc: &mut Value, op: &Value) -> Reply<()> {
    keys(op, "op ids anchor atMm")?;
    let mut units = groups::selection(doc, &op["ids"])?;
    // Match normal multiselection behavior for individually locked objects.
    // A group containing a locked child must never move just some of its parts.
    units.retain(|unit| {
        unit.nodes.len() > 1 || doc["nodes"][unit.nodes[0]]["locks"]["position"] != true
    });
    let anchor = units
        .iter()
        .flat_map(|unit| &unit.nodes)
        .map(|i| &doc["nodes"][*i])
        .find(|node| node["id"] == op["anchor"])
        .ok_or_else(|| invalid("移动目标不在选区"))?;
    let f = BoxMm::read(anchor)?;
    let xy = &op["atMm"];
    if !scidraw_geometry::point(xy) {
        return Err(blocked("位置无效"));
    }
    let map = Map::translation(mm(&xy[0])? - f.x, mm(&xy[1])? - f.y);
    transform(doc, &units, &vec![map; units.len()], false)
}

fn distribute(rects: &mut [BoxMm], horizontal: bool) -> Reply<()> {
    if rects.len() < 3 {
        return Err(invalid("等间距分布至少需要三个图形或组"));
    }
    let start = |r: BoxMm| if horizontal { r.x } else { r.y };
    let extent = |r: BoxMm| if horizontal { r.w } else { r.h };
    let mut order: Vec<_> = (0..rects.len()).collect();
    order.sort_by(|&a, &b| start(rects[a]).total_cmp(&start(rects[b])));
    let last = rects[*order.last().unwrap()];
    let mut cursor = start(rects[order[0]]);
    let used: f64 = rects.iter().copied().map(extent).sum();
    let gap = (start(last) + extent(last) - cursor - used) / (rects.len() - 1) as f64;
    if gap < -0.0001 {
        return Err(blocked("分布空间不足，请拉开首尾间距或使用矩阵排版"));
    }
    for i in order {
        if horizontal {
            rects[i].x = cursor;
        } else {
            rects[i].y = cursor;
        }
        cursor += extent(rects[i]) + gap;
    }
    Ok(())
}

/// Make all columns fit using the real dimensions of each member. Successful
/// layouts leave space between neighbors, including differently sized groups.
fn fit_columns(rects: &mut [BoxMm], cols: &[Vec<usize>], w: f64, h: f64) -> bool {
    let widths: Vec<_> = cols
        .iter()
        .map(|col| col.iter().map(|&i| rects[i].w).fold(0., f64::max))
        .collect();
    let spacing = |room: f64, n: usize| room / (n + 1) as f64;
    let sx = spacing(w - widths.iter().sum::<f64>(), cols.len());
    if sx < 1. {
        return false;
    }
    let mut left = sx;
    for (column, &width) in cols.iter().zip(&widths) {
        let sy = spacing(
            h - column.iter().map(|&i| rects[i].h).sum::<f64>(),
            column.len(),
        );
        if sy < 1. {
            return false;
        }
        let mut top = sy;
        for &i in column {
            rects[i].x = left + (width - rects[i].w) / 2.;
            rects[i].y = top;
            top += rects[i].h + sy;
        }
        left += width + sx;
    }
    true
}
fn arrange_automatically(
    doc: &Value,
    units: &[Unit],
    rects: &mut [BoxMm],
    flow: bool,
) -> Reply<()> {
    let board = &doc["boards"][0];
    let w = mm(&board["widthMm"])?;
    let h = mm(&board["heightMm"])?;
    // Fixed bends or unselected obstacles may rule out a particular grid.
    // Probe a bounded number of alternatives, never moving an external bend.
    let original = rects.to_vec();
    let mut tries = 0;
    let mut routable = |candidate: &[BoxMm]| -> Reply<bool> {
        if array(&doc["edges"]).is_empty() || tries >= 4 {
            return Ok(true);
        }
        tries += 1;
        let mut trial = doc.clone();
        let maps: Vec<_> = original
            .iter()
            .zip(candidate)
            .map(|(&a, &b)| Map::between(a, b))
            .collect();
        transform(&mut trial, units, &maps, false)?;
        Ok(scidraw_geometry::board_routes(&trial).is_ok())
    };
    if flow {
        let mut map = HashMap::new();
        for unit in units {
            for &idx in &unit.nodes {
                map.insert(id(&doc["nodes"][idx]), unit.key.as_str());
            }
        }
        let mut edges = vec![];
        for edge in array(&doc["edges"]) {
            if let (Some(a), Some(b)) = (
                map.get(text(&edge["from"][0])),
                map.get(text(&edge["to"][0])),
            ) {
                if a != b {
                    edges.push(json!({"from":[a],"to":[b]}));
                }
            }
        }
        if !edges.is_empty() {
            let targets: Vec<_> = units.iter().map(|t| t.key.as_str()).collect();
            if let Ok(depth) = levels(&targets, &edges) {
                let mut cols = vec![vec![]; depth.iter().max().copied().unwrap_or_default() + 1];
                for (i, level) in depth.into_iter().enumerate() {
                    cols[level].push(i)
                }
                if fit_columns(rects, &cols, w, h) && routable(rects)? {
                    return Ok(());
                }
            }
        }
    }
    // Unconnected components and cycles need no invented graph ordering.
    // Prefer square-ish cells, searching alternative column counts if needed.
    let n = rects.len();
    let ideal = (n as f64 * w / h).sqrt();
    let mut options: Vec<_> = (1..=n).collect();
    options.sort_by(|&a, &b| {
        (a as f64 - ideal)
            .abs()
            .total_cmp(&(b as f64 - ideal).abs())
    });
    // Use uniform cells where possible, otherwise measure rows and columns
    // individually. A full-width title or rule need not inflate every row.
    let centers = |mut lengths: Vec<f64>, total: f64| -> Option<Vec<f64>> {
        let count = lengths.len() as f64;
        let largest = lengths.iter().copied().fold(0., f64::max);
        if (largest + 1.) * count <= total {
            let step = total / count;
            return Some(
                (0..lengths.len())
                    .map(|i| (i as f64 + 0.5) * step)
                    .collect(),
            );
        }
        let gap = (total - lengths.iter().sum::<f64>()) / (count + 1.);
        if gap < 1. {
            return None;
        }
        let mut cursor = gap;
        for size in &mut lengths {
            let width = *size;
            *size = cursor + width / 2.;
            cursor += width + gap;
        }
        Some(lengths)
    };
    for columns in options {
        let mut widths = vec![0_f64; columns];
        let mut heights = vec![0_f64; n.div_ceil(columns)];
        for (i, r) in rects.iter().enumerate() {
            widths[i % columns] = widths[i % columns].max(r.w);
            heights[i / columns] = heights[i / columns].max(r.h);
        }
        let (Some(xs), Some(ys)) = (centers(widths, w), centers(heights, h)) else {
            continue;
        };
        for (i, r) in rects.iter_mut().enumerate() {
            r.x = xs[i % columns] - r.w / 2.;
            r.y = ys[i / columns] - r.h / 2.;
        }
        if routable(rects)? {
            return Ok(());
        }
    }
    Err(blocked("画板空间或连线路径不足，请减少排版对象或增大画板"))
}

pub(super) fn arrange(doc: &mut Value, op: &Value) -> Reply<()> {
    keys(op, "op ids kind factor")?;
    let units = groups::selection(doc, &op["ids"])?;
    let kind = text(&op["kind"]);
    let old = units
        .iter()
        .map(|unit| bounds(doc, unit, matches!(kind, "auto" | "grid")))
        .collect::<Reply<Vec<_>>>()?;
    if kind == "scale" {
        let factor = mm(&op["factor"])?;
        if !(0.05..=10.).contains(&factor) {
            return Err(invalid("缩放比例应为 5% 到 1000%"));
        }
        let r = old.iter().copied().reduce(BoxMm::union).unwrap();
        let map = Map {
            sx: factor,
            sy: factor,
            tx: (r.x + r.w / 2.) * (1. - factor),
            ty: (r.y + r.h / 2.) * (1. - factor),
        };
        return transform(doc, &units, &vec![map; units.len()], true);
    }
    if units.len() < 2 {
        return Err(invalid("请至少选择两个独立图形或组"));
    }
    let mut target = old.clone();
    let anchor = target[0];
    match kind {
        "distributeX" | "distributeY" => distribute(&mut target, kind == "distributeX")?,
        "auto" | "grid" => arrange_automatically(doc, &units, &mut target, kind == "auto")?,
        _ => {
            for (i, r) in target.iter_mut().enumerate().skip(1) {
                let before = *r;
                match kind {
                    "left" => r.x = anchor.x,
                    "hCenter" => r.x = anchor.x + (anchor.w - r.w) / 2.,
                    "right" => r.x = anchor.x + anchor.w - r.w,
                    "top" => r.y = anchor.y,
                    "vCenter" => r.y = anchor.y + (anchor.h - r.h) / 2.,
                    "bottom" => r.y = anchor.y + anchor.h - r.h,
                    "sameWidth" => r.w = anchor.w,
                    "sameHeight" => r.h = anchor.h,
                    "sameSize" => {
                        r.w = anchor.w;
                        r.h = anchor.h;
                    }
                    _ => return Err(invalid("未知排版方式")),
                }
                if (r.w != before.w || r.h != before.h)
                    && units[i]
                        .nodes
                        .iter()
                        .any(|j| scidraw_geometry::transform::constrained(&doc["nodes"][*j]))
                {
                    let k = match kind {
                        "sameWidth" => r.w / before.w,
                        "sameHeight" => r.h / before.h,
                        _ => (r.w / before.w).min(r.h / before.h),
                    };
                    r.w = before.w * k;
                    r.h = before.h * k;
                }
            }
        }
    }
    let transforms: Vec<_> = old
        .into_iter()
        .zip(target)
        .map(|(a, b)| Map::between(a, b))
        .collect();
    transform(doc, &units, &transforms, false)
}

fn scale_stroke(style: &mut Value, factor: f64) -> Reply<()> {
    if let Some(width) = style.get_mut("strokePt") {
        *width = (mm(width)? * factor).into();
        if !scidraw_geometry::stroke_pt(width) {
            return Err(blocked("缩放后线宽超出 0.01 到 60 pt"));
        }
    }
    Ok(())
}

/// Change final print dimensions as one transaction, including manual paths.
pub(super) fn publication(doc: &mut Value, op: &Value) -> Reply<()> {
    keys(op, "op widthMm heightMm mode profile")?;
    let w = mm(&op["widthMm"])?;
    let current = &doc["boards"][0];
    let scale = w / mm(&current["widthMm"])?;
    let mode = text(&op["mode"]);
    let h = if mode == "scale" {
        round(mm(&current["heightMm"])? * scale)
    } else {
        mm(&op["heightMm"])?
    };
    if !(10.0..=1000.).contains(&w) || !(10.0..=1000.).contains(&h) {
        return Err(invalid("画板宽高应为 10 至 1000 mm"));
    }
    let profile = text(&op["profile"]);
    if !matches!(
        profile,
        "single-85" | "double-170" | "manuscript-156" | "custom"
    ) {
        return Err(invalid("未知排版预设"));
    }
    doc["boards"][0]["profile"] = profile.into();
    doc["boards"][0]["widthMm"] = w.into();
    doc["boards"][0]["heightMm"] = h.into();
    match mode {
        "paper" => {}
        "scale" => {
            let map = Map {
                sx: scale,
                sy: scale,
                tx: 0.,
                ty: 0.,
            };
            for n in doc["nodes"].as_array_mut().unwrap() {
                if scale == 1. {
                    continue;
                }
                if n["locks"]["style"] == true {
                    return Err(blocked("样式已锁定，无法等比缩放。可选择重新排版。"));
                }
                map.apply(n, true)?;
                // A frame touching the paper edge can overshoot by a micron
                // when its origin and length both round up. Keep the far edge
                // on the paper without changing the scale of the whole figure.
                let frame = &mut n["frameMm"];
                for (axis, extent, limit) in [("x", "w", w), ("y", "h", h)] {
                    let available = limit - mm(&frame[axis])?;
                    let overshoot = mm(&frame[extent])? - available;
                    if (0.0001..=0.00151).contains(&overshoot) {
                        frame[extent] = round(available).min(available).into();
                    }
                }
                let s = &mut n["overrides"];
                scale_stroke(s, scale)?;
                if let Some(r) = s.get_mut("radiusMm") {
                    *r = round(mm(r)? * scale).into();
                }
                if let Some(shadow) = s.get_mut("shadow") {
                    for k in ["x", "y"] {
                        shadow[k] = round(mm(&shadow[k])? * scale).into();
                    }
                }
                s["printScale"] = (s["printScale"].as_f64().unwrap_or(1.) * scale).into();
            }
            for e in doc["edges"].as_array_mut().unwrap() {
                if scale == 1. {
                    continue;
                }
                if e["locked"] == true {
                    return Err(blocked("画板含已锁定的连线"));
                }
                scale_stroke(e, scale)?;
                e["printScale"] = (e["printScale"].as_f64().unwrap_or(1.) * scale).into();
                for point in e["points"].as_array_mut().unwrap() {
                    *point = json!(map.point(mm(&point[0])?, mm(&point[1])?));
                }
            }
            if let Some(guides) = doc.get_mut("guides").and_then(Value::as_array_mut) {
                for g in guides {
                    g["mm"] = round(mm(&g["mm"])? * scale).into();
                }
            }
        }
        "reflow" => {
            let ids: Value = array(&doc["nodes"])
                .iter()
                .map(|n| n["id"].clone())
                .collect();
            if !array(&ids).is_empty() {
                let units = groups::selection(doc, &ids)?;
                if units.len() == 1 {
                    let b = bounds(doc, &units[0], true)?;
                    let map = Map::translation((w - b.w) / 2. - b.x, (h - b.h) / 2. - b.y);
                    transform(doc, &units, &[map], false)?;
                } else {
                    arrange(
                        doc,
                        &json!({"op":"arrange.selection","kind":"auto","ids":ids}),
                    )?;
                }
            }
        }
        _ => return Err(invalid("未知尺寸调整模式")),
    }
    Ok(())
}

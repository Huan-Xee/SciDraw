//! Boolean edits operate on the rendered outline, before stroking. Each
//! operand uses nonzero winding, as do the editor, SVG and Quartz. Keep the
//! opposite winding of holes when converting the result to a single path.
use super::*;
use i_overlay::{
    core::{fill_rule::FillRule, overlay::Overlay, overlay_rule::OverlayRule},
    i_float::int::point::IntPoint,
};
use scidraw_geometry as g;
use std::{f64::consts::TAU, fmt::Write};

type Point = [f64; 2];
type Polygon = Vec<Vec<IntPoint>>;
const TOLERANCE: f64 = 0.005; // mm before conversion to integer micrometres
const MAX_VERTICES: usize = 16384;

fn operation(kind: &str) -> Reply<(OverlayRule, &'static str)> {
    match kind {
        "union" => Ok((OverlayRule::Union, "合并")),
        "difference" => Ok((OverlayRule::Difference, "相减")),
        "intersection" => Ok((OverlayRule::Intersect, "相交")),
        "xor" => Ok((OverlayRule::Xor, "异或")),
        _ => Err(invalid("无效的布尔运算类型")),
    }
}

fn complex() -> Value {
    reject("RESOURCE_LIMIT", "轮廓过于复杂，请先简化路径或分批运算")
}
fn unsupported() -> Value {
    invalid("请选择矩形、椭圆或仅含一条闭合路径的无文字图形")
}
fn bounds_error() -> Value {
    reject("LAYOUT_BLOCKED", "运算轮廓超出画板，请先将图形移回画板内")
}
fn number_mm(n: &Value) -> Reply<f64> {
    n.as_f64().filter(|n| n.is_finite()).ok_or_else(unsupported)
}
fn point([x, y]: Point) -> Reply<IntPoint> {
    // Library control points may extend a little beyond a 1000 mm board.
    // The clipper's safe range is +/- 2^30, well outside these bounds.
    if x.abs() > 10_000. || y.abs() > 10_000. || !x.is_finite() || !y.is_finite() {
        return Err(bounds_error());
    }
    Ok(IntPoint::new(
        (x * 1000.).round() as i32,
        (y * 1000.).round() as i32,
    ))
}
fn mm(value: i32) -> f64 {
    f64::from(value) / 1000.
}

fn mix(a: Point, b: Point, t: f64) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

// Distance to the finite chord handles cusps, control points beyond the
// endpoints and curves returning to their starting point.
fn flat(p: Point, a: Point, b: Point) -> bool {
    let (x, y) = (b[0] - a[0], b[1] - a[1]);
    let len = x * x + y * y;
    let t = if len == 0. {
        0.
    } else {
        ((p[0] - a[0]) * x + (p[1] - a[1]) * y) / len
    };
    let [u, v] = mix(a, b, t.clamp(0., 1.));
    (p[0] - u).hypot(p[1] - v) <= TOLERANCE
}

struct Builder {
    matrix: g::transform::Matrix,
    remaining: usize,
    ring: Vec<IntPoint>,
}
impl Builder {
    fn push(&mut self, p: Point) -> Reply<()> {
        self.remaining = self.remaining.checked_sub(1).ok_or_else(complex)?;
        let p = point(g::transform::apply(self.matrix, p))?;
        if self.ring.last() != Some(&p) {
            self.ring.push(p)
        }
        Ok(())
    }
    // Recursive de Casteljau subdivision maintains the same error bound
    // after non-uniform scaling, since input points are in board coordinates.
    fn cubic(&mut self, [a, b, c, d]: [Point; 4], depth: u8) -> Reply<()> {
        if flat(b, a, d) && flat(c, a, d) {
            return self.push(d);
        }
        if depth == 18 {
            return Err(complex());
        }
        let (ab, bc, cd) = (mix(a, b, 0.5), mix(b, c, 0.5), mix(c, d, 0.5));
        let (abc, bcd) = (mix(ab, bc, 0.5), mix(bc, cd, 0.5));
        let mid = mix(abc, bcd, 0.5);
        self.cubic([a, ab, abc, mid], depth + 1)?;
        self.cubic([mid, bcd, cd, d], depth + 1)
    }
    fn finish_ring(&mut self, out: &mut Polygon) -> Reply<()> {
        if self.ring.last() == self.ring.first() {
            self.ring.pop();
        }
        if self.ring.len() < 3 {
            return Err(invalid("闭合轮廓没有足够的有效顶点"));
        }
        out.push(std::mem::take(&mut self.ring));
        Ok(())
    }
    fn path(&mut self, d: &str) -> Reply<Polygon> {
        // These are geometry::node_parts paths, not arbitrary SVG input.
        // Their coordinates are absolute, including in nested subpaths.
        let mut tokens = d.split_ascii_whitespace();
        let mut p = [0., 0.];
        let mut out = Polygon::new();
        while let Some(cmd) = tokens.next() {
            let mut n = || {
                tokens
                    .next()
                    .and_then(|s| s.parse::<f64>().ok())
                    .filter(|n| n.abs() <= 10_000.)
                    .ok_or_else(unsupported)
            };
            if cmd == "M" && self.ring.is_empty() {
                p = [n()?, n()?];
                self.push(p)?;
                continue;
            }
            if self.ring.is_empty() {
                return Err(unsupported());
            }
            match cmd {
                "L" | "H" | "V" => {
                    if cmd != "V" {
                        p[0] = n()?
                    }
                    if cmd != "H" {
                        p[1] = n()?
                    }
                    self.push(p)?;
                }
                "Q" => {
                    let q = [n()?, n()?];
                    let end = [n()?, n()?];
                    self.cubic([p, mix(p, q, 2. / 3.), mix(end, q, 2. / 3.), end], 0)?;
                    p = end;
                }
                "C" => {
                    let b = [n()?, n()?];
                    let c = [n()?, n()?];
                    let end = [n()?, n()?];
                    self.cubic([p, b, c, end], 0)?;
                    p = end;
                }
                "Z" => self.finish_ring(&mut out)?,
                _ => return Err(unsupported()),
            }
        }
        if !self.ring.is_empty() || out.is_empty() {
            return Err(invalid("路径尚未闭合，请先闭合所有子路径"));
        }
        Ok(out)
    }
    fn outline(&mut self, part: &Value) -> Reply<Polygon> {
        if part["kind"] == "path" {
            return self.path(text(&part["d"]));
        }
        let x = number_mm(&part["x"])?;
        let y = number_mm(&part["y"])?;
        let w = number_mm(&part["w"])?;
        let h = number_mm(&part["h"])?;
        match text(&part["kind"]) {
            "rect" if part["r"].as_f64().is_some_and(|r| r > 0.) => {
                let r = number_mm(&part["r"])?.min(w.min(h) / 2.);
                let quarter = (TAU / 8. / (1. - (TOLERANCE / r).min(1.)).acos())
                    .ceil()
                    .max(3.) as usize;
                for (index, [cx, cy]) in [
                    [x + w - r, y + r],
                    [x + w - r, y + h - r],
                    [x + r, y + h - r],
                    [x + r, y + r],
                ]
                .into_iter()
                .enumerate()
                {
                    for j in 0..=quarter {
                        let (s, c) =
                            ((index as f64 - 1. + j as f64 / quarter as f64) * TAU / 4.).sin_cos();
                        self.push([cx + c * r, cy + s * r])?;
                    }
                }
            }
            "rect" => {
                for p in [[x, y], [x + w, y], [x + w, y + h], [x, y + h]] {
                    self.push(p)?;
                }
            }
            "ellipse" => {
                // A multiple of four always includes all four extrema.
                let r = w.max(h) / 2.;
                let quarter = (TAU / 8. / (1. - TOLERANCE / r).acos()).ceil() as usize;
                let count = quarter.max(4) * 4;
                for i in 0..count {
                    let (s, c) = (TAU * i as f64 / count as f64).sin_cos();
                    self.push([x + w * (1. + c) / 2., y + h * (1. + s) / 2.])?;
                }
            }
            _ => return Err(unsupported()),
        }
        let mut out = Polygon::new();
        self.finish_ring(&mut out)?;
        Ok(out)
    }
}

// Limit the number of potential segment intersections before the clipper
// allocates its graph. A short self-intersecting path may expand quadratically.
fn check_complexity(a: &Polygon, b: &Polygon) -> Reply<()> {
    let mut spans = Vec::new();
    for ring in a.iter().chain(b) {
        for (p, q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            spans.push((p.x.min(q.x), p.x.max(q.x), p.y.min(q.y), p.y.max(q.y)));
        }
    }
    if spans.len() > MAX_VERTICES * 2 {
        return Err(complex());
    }
    spans.sort_unstable();
    let mut overlaps = 0;
    let mut comparisons = 0;
    for (i, &(_, right, top, bottom)) in spans.iter().enumerate() {
        for &(x, _, y, z) in &spans[i + 1..] {
            if x > right {
                break;
            }
            comparisons += 1;
            if comparisons > 8_000_000 {
                return Err(complex());
            }
            if y <= bottom && z >= top {
                overlaps += 1;
                if overlaps > 100_000 {
                    return Err(complex());
                }
            }
        }
    }
    Ok(())
}

fn clip(a: &Polygon, b: &Polygon, rule: OverlayRule) -> Reply<Polygon> {
    check_complexity(a, b)?;
    let result = Overlay::<i32>::from_subj_and_clip(a, b).overlay(rule, FillRule::NonZero);
    let out: Polygon = result.into_iter().flatten().collect();
    if out.iter().map(Vec::len).sum::<usize>() > MAX_VERTICES {
        return Err(complex());
    }
    Ok(out)
}

// Balance the reductions so merging many disjoint shapes does not repeatedly
// clip an ever-growing list of contours.
fn combine(parts: &[Polygon], rule: OverlayRule) -> Reply<Polygon> {
    if parts.is_empty() {
        return Ok(Vec::new());
    }
    if let [single] = parts {
        return Ok(single.clone());
    }
    let (left, right) = parts.split_at(parts.len() / 2);
    clip(&combine(left, rule)?, &combine(right, rule)?, rule)
}

fn result_node(
    board: &Value,
    outline: Polygon,
    paint: &Value,
    source: &Value,
    label: &str,
) -> Reply<Value> {
    let mut points = outline.iter().flatten();
    let first = points
        .next()
        .ok_or_else(|| invalid("布尔运算结果为空，已保留原图形"))?;
    let (mut x, mut y, mut right, mut bottom) = (first.x, first.y, first.x, first.y);
    for p in points {
        x = x.min(p.x);
        y = y.min(p.y);
        right = right.max(p.x);
        bottom = bottom.max(p.y);
    }
    let width = number_mm(&board["widthMm"])?;
    let height = number_mm(&board["heightMm"])?;
    if x < 0 || y < 0 || mm(right) > width + 0.0001 || mm(bottom) > height + 0.0001 {
        return Err(bounds_error());
    }
    // Very narrow slivers still need a 0.05 mm selection frame. Move its
    // origin inward near the board edge without moving the actual outline.
    x = x.min((width * 1000.).floor() as i32 - 50);
    y = y.min((height * 1000.).floor() as i32 - 50);
    let w = mm((right - x).max(50));
    let h = mm((bottom - y).max(50));
    let mut path = String::new();
    for ring in outline {
        for (i, p) in ring.iter().enumerate() {
            if !path.is_empty() {
                path.push(' ')
            }
            let command = if i == 0 { 'M' } else { 'L' };
            write!(path, "{command} {} {}", mm(p.x - x), mm(p.y - y)).unwrap();
        }
        path.push_str(" Z");
    }
    if path.len() > 256 * 1024 {
        return Err(complex());
    }
    let key = project::uid();
    let scale = source["overrides"]["printScale"].as_f64().unwrap_or(1.);
    let sw = if source["type"] == "core.vector" {
        number_mm(&source["params"]["sw"])?
    } else {
        paint["sw"].as_f64().unwrap_or(0.) / scale
    };
    let fill = g::color(&paint["fill"]);
    let stroke = g::color(&paint["stroke"]) && sw > 0.;
    let params = json!({"d":path,"w":w,"h":h,"sw":sw,"stroke":stroke,"fill":fill});
    let def = g::get("core.vector").ok_or_else(unsupported)?;
    let mut n = g::make_node(def, &json!([mm(x), mm(y)]), &params, &key, id(board))?;
    n["frameMm"]["w"] = w.into();
    n["frameMm"]["h"] = h.into();
    n["name"] = format!("{label}图形").into();
    if fill {
        n["overrides"]["fill"] = paint["fill"].clone()
    }
    if stroke {
        n["overrides"]["accent"] = paint["stroke"].clone();
        if let Some(width) = source["overrides"].get("strokePt") {
            n["overrides"]["strokePt"] = width.clone();
        }
    }
    for k in ["opacity", "gradient", "shadow"] {
        if let Some(v) = source["overrides"]
            .get(k)
            .filter(|_| k != "gradient" || fill)
        {
            n["overrides"][k] = v.clone();
        }
    }
    if scale != 1. {
        n["overrides"]["printScale"] = scale.into()
    }
    Ok(n)
}

pub(super) fn apply(doc: &mut Value, op: &Value) -> Reply<String> {
    keys(op, "op ids kind")?;
    let (rule, label) = operation(text(&op["kind"]))?;
    let ids = array(&op["ids"]);
    if ids.len() < 2 || ids.len() > 1000 || !ids.iter().all(g::id) {
        return Err(invalid("请选择至少两个独立的闭合图形"));
    }
    let selected: HashSet<_> = ids.iter().map(text).collect();
    if selected.len() != ids.len() {
        return Err(invalid("不能重复选择同一图形"));
    }
    let units = groups::selection(doc, &op["ids"])?;
    if units.len() != ids.len() || units.iter().any(|u| u.nodes.len() != 1) {
        return Err(invalid("布尔运算前请先取消编组"));
    }
    if array(&doc["edges"])
        .iter()
        .any(|e| selected.contains(text(&e["from"][0])) || selected.contains(text(&e["to"][0])))
    {
        return Err(invalid("所选图形仍连接到其他对象，请先断开连线"));
    }
    let board = &doc["boards"][0];
    let mut builder = Builder {
        matrix: g::transform::IDENTITY,
        remaining: MAX_VERTICES,
        ring: Vec::new(),
    };
    let mut parts = Vec::new();
    let mut paint = Value::Null;
    let source = &doc["nodes"][units[0].nodes[0]];
    for unit in units {
        let n = &doc["nodes"][unit.nodes[0]];
        if ["position", "params", "style"]
            .iter()
            .any(|k| n["locks"][k] == true)
        {
            return Err(reject("OBJECT_LOCKED", "请先解锁所选图形"));
        }
        let ty = text(&n["type"]);
        if !matches!(ty, "core.shape" | "core.ellipse" | "core.vector")
            && !ty.starts_with("core.lib-")
        {
            return Err(unsupported());
        }
        // The immediately preceding op in this batch may have resized or
        // restyled a shape. Check bounds before its replacement can hide it.
        let frame = &n["frameMm"];
        for (axis, extent, bound) in [("x", "w", "widthMm"), ("y", "h", "heightMm")] {
            if !g::num(&frame[axis], 0., 1000.)
                || !g::num(&frame[extent], 0.05, 1000.)
                || number_mm(&frame[axis])? + number_mm(&frame[extent])?
                    > number_mm(&board[bound])? + 0.0001
            {
                return Err(bounds_error());
            }
        }
        builder.matrix = g::transform::matrix(n);
        let mut clean = n.clone();
        if let Some(style) = clean["overrides"].as_object_mut() {
            style.remove("shadow");
        }
        let rendered = g::node_parts(&clean)?;
        let [part] = array(&rendered) else {
            return Err(unsupported());
        };
        let raw = builder.outline(part)?;
        let polygon = clip(&raw, &Vec::new(), OverlayRule::Subject)?;
        if polygon.is_empty() {
            return Err(invalid("所选轮廓没有有效面积"));
        }
        if parts.is_empty() {
            // Save the underlying stroke and the explicit point-size override
            // separately. Resetting the pen must restore its original width.
            paint = if n["overrides"].get("strokePt").is_some() {
                let mut base = clean;
                base["overrides"]
                    .as_object_mut()
                    .unwrap()
                    .remove("strokePt");
                g::node_parts(&base)?[0].clone()
            } else {
                part.clone()
            };
        }
        parts.push(polygon);
    }
    let result = if rule == OverlayRule::Difference {
        let cuts = combine(&parts[1..], OverlayRule::Union)?;
        clip(&parts[0], &cuts, rule)?
    } else {
        combine(&parts, rule)?
    };
    let node = result_node(board, result, &paint, source, label)?;
    let key = id(&node).to_owned();

    // Preserve all unrelated stacking positions. Put the result at the
    // topmost selected layer, while paint comes from the first selection.
    let order = doc["order"].as_array_mut().ok_or_else(unsupported)?;
    let last = order
        .iter_mut()
        .rev()
        .find(|v| selected.contains(text(v)))
        .ok_or_else(unsupported)?;
    *last = key.clone().into();
    order.retain(|v| !selected.contains(text(v)));
    let nodes = doc["nodes"].as_array_mut().unwrap();
    nodes.retain(|n| !selected.contains(id(n)));
    nodes.push(node);
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coincident_bezier_endpoints_retain_the_enclosed_area() {
        let mut builder = Builder {
            matrix: g::transform::IDENTITY,
            remaining: MAX_VERTICES,
            ring: vec![],
        };
        let poly = builder.path("M 10 10 C 30 10 10 30 10 10 Z").unwrap();
        let out = clip(&poly, &vec![], OverlayRule::Subject).unwrap();
        assert_eq!(out.len(), 1);
        assert!(out[0].len() > 10);
    }

    #[test]
    fn guard_before_expanding_a_dense_crossing_graph() {
        let dense: Polygon = vec![(0..512)
            .flat_map(|i| [IntPoint::new(0, i), IntPoint::new(1000, 1000 - i)])
            .collect()];
        let err = clip(&dense, &vec![], OverlayRule::Subject).unwrap_err();
        assert_eq!(err["code"], "RESOURCE_LIMIT");
    }
}

//! Edit the anchors and controls of one contour at a time. Keep every
//! subpath and the original object ID. Merely opening the editor is read-only.
//! Coordinates in this module are absolute, before the node's affine map.
use super::*;
use std::fmt::Write;

type Point = [f64; 2];
const MAX_ANCHORS: usize = 1024;
const K: f64 = 0.5522847498307936;
fn unsupported() -> V {
    invalid("请选择基础图形或单路径矢量图形")
}
fn midpoint(a: Point, b: Point) -> Point {
    [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]
}
fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}

#[derive(Clone, Debug)]
struct Knot {
    p: Point,
    // Incoming segment. Empty, one and two controls mean L, Q and C.
    controls: Vec<Point>,
}
impl Knot {
    fn straight(p: Point) -> Self {
        Self {
            p,
            controls: vec![],
        }
    }
    fn cubic(p: Point, a: Point, b: Point) -> Self {
        Self {
            p,
            controls: vec![a, b],
        }
    }
    // De Casteljau at t=1/2. Inserting a point never flattens the curve.
    fn split(&self, prev: Point) -> (Self, Self) {
        let end = self.p;
        match self.controls.as_slice() {
            [a, b] => {
                let (u, v, w) = (midpoint(prev, *a), midpoint(*a, *b), midpoint(*b, end));
                let (left, right) = (midpoint(u, v), midpoint(v, w));
                (
                    Self::cubic(midpoint(left, right), u, left),
                    Self::cubic(end, right, w),
                )
            }
            [a] => {
                let (u, v) = (midpoint(prev, *a), midpoint(*a, end));
                (
                    Self {
                        p: midpoint(u, v),
                        controls: vec![u],
                    },
                    Self {
                        p: end,
                        controls: vec![v],
                    },
                )
            }
            _ => (Self::straight(midpoint(prev, end)), self.clone()),
        }
    }
}
#[derive(Default)]
struct Contour {
    points: Vec<Knot>,
    closed: bool,
}
impl Contour {
    fn prev(&self, i: usize) -> Option<Point> {
        if i == 0 && !self.closed {
            return None;
        }
        Some(self.points[if i == 0 { self.points.len() - 1 } else { i - 1 }].p)
    }
    fn close(&mut self) {
        self.closed = true;
        if self.points.len() > 1 && self.points[0].p == self.points.last().unwrap().p {
            let end = self.points.pop().unwrap();
            self.points[0].controls = end.controls;
        }
    }
    fn modify(&mut self, i: usize, op: &V, m: transform::Matrix) -> Result<()> {
        let prev = self.prev(i);
        let anchor = self.points[i].p;
        match text(&op["action"]) {
            "move" => {
                let d = &op["delta"];
                ensure(
                    array(d).len() == 2 && array(d).iter().all(|v| num(v, -2000., 2000.)),
                    "顶点位移无效",
                )?;
                let diff = transform::vector(transform::inverse(m), [real(&d[0]), real(&d[1])]);
                if let Some(control) = op.get("control") {
                    let k = control
                        .as_u64()
                        .filter(|i| *i <= 1)
                        .ok_or_else(unsupported)? as usize;
                    let p = self.points[i].controls.get_mut(k).ok_or_else(unsupported)?;
                    *p = add(*p, diff);
                } else {
                    self.points[i].p = add(anchor, diff);
                    if let Some(p) = self.points[i].controls.last_mut() {
                        *p = add(*p, diff);
                    }
                    if self.closed || i + 1 < self.points.len() {
                        let next = (i + 1) % self.points.len();
                        if let Some(p) = self.points[next].controls.first_mut() {
                            *p = add(*p, diff);
                        }
                    }
                }
            }
            "insert" => {
                let (u, v) = self.points[i].split(prev.ok_or_else(unsupported)?);
                self.points[i] = v;
                // Inserting in the closing edge keeps M on the original anchor.
                if i == 0 {
                    self.points.push(u);
                } else {
                    self.points.insert(i, u);
                }
            }
            "remove" => {
                ensure(
                    self.points.len() > if self.closed { 3 } else { 2 },
                    "无法继续删除顶点",
                )?;
                self.points.remove(i);
                if i == 0 && !self.closed {
                    self.points[0].controls.clear();
                }
            }
            "curve" => {
                let start = prev.ok_or_else(unsupported)?;
                let at = |t: f64| {
                    [
                        start[0] * (1. - t) + anchor[0] * t,
                        start[1] * (1. - t) + anchor[1] * t,
                    ]
                };
                self.points[i].controls = vec![at(1. / 3.), at(2. / 3.)];
            }
            "line" => self.points[i].controls.clear(),
            _ => return Err(unsupported()),
        }
        Ok(())
    }
}
fn ellipse([x, y, w, h]: [f64; 4]) -> Contour {
    let (a, b) = (w / 2., h / 2.);
    let (u, v) = (x + a, y + b);
    let (r, d) = (x + w, y + h);
    let (p, q) = (a * K, b * K);
    Contour {
        closed: true,
        points: vec![
            Knot::cubic([u, y], [x, v - q], [u - p, y]),
            Knot::cubic([r, v], [u + p, y], [r, v - q]),
            Knot::cubic([u, d], [r, v + q], [u + p, d]),
            Knot::cubic([x, v], [u - p, d], [x, v + q]),
        ],
    }
}
fn rectangle([x, y, w, h]: [f64; 4], radius: f64) -> Contour {
    let (u, v) = (x + w, y + h);
    let r = radius.min(w.min(h) / 2.);
    if r <= 0. {
        return Contour {
            closed: true,
            points: [[x, y], [u, y], [u, v], [x, v]].map(Knot::straight).into(),
        };
    }
    let t = r * (1. - K);
    let mut points = vec![Knot::cubic([x + r, y], [x, y + t], [x + t, y])];
    if w > r * 2. {
        points.push(Knot::straight([u - r, y]));
    }
    points.push(Knot::cubic([u, y + r], [u - t, y], [u, y + t]));
    if h > r * 2. {
        points.push(Knot::straight([u, v - r]));
    }
    points.push(Knot::cubic([u - r, v], [u, v - t], [u - t, v]));
    if w > r * 2. {
        points.push(Knot::straight([x + r, v]));
    }
    points.push(Knot::cubic([x, v - r], [x + t, v], [x, v - t]));
    if h > r * 2. {
        points.push(Knot::straight([x, y + r]));
    }
    Contour {
        closed: true,
        points,
    }
}
fn parse(d: &str) -> Result<Vec<Contour>> {
    let mut values = d.split_ascii_whitespace();
    let mut result = Vec::new();
    let mut shape = Contour::default();
    let mut prev = [0., 0.];
    let mut count = 0;
    while let Some(cmd) = values.next() {
        let mut val = || {
            values
                .next()
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|x| x.is_finite())
                .ok_or_else(unsupported)
        };
        let mut controls = vec![];
        if cmd == "M" && !shape.points.is_empty() {
            result.push(std::mem::take(&mut shape));
        }
        if cmd == "Z" {
            ensure(!shape.points.is_empty() && !shape.closed, "闭合路径无效")?;
            shape.close();
            prev = shape.points[0].p;
            continue;
        }
        ensure(
            !shape.closed && (cmd == "M" || !shape.points.is_empty()),
            "路径缺少起点",
        )?;
        let p = match cmd {
            "H" => [val()?, prev[1]],
            "V" => [prev[0], val()?],
            "M" | "L" | "Q" | "C" => {
                if matches!(cmd, "Q" | "C") {
                    controls.push([val()?, val()?]);
                }
                if cmd == "C" {
                    controls.push([val()?, val()?]);
                }
                [val()?, val()?]
            }
            _ => return Err(unsupported()),
        };
        prev = p;
        count += 1;
        ensure(count <= MAX_ANCHORS + 1, "顶点数量过多，请先简化路径")?;
        shape.points.push(Knot { p, controls });
    }
    if !shape.points.is_empty() {
        result.push(shape);
    }
    ensure(
        !result.is_empty() && result.iter().all(|c| c.points.len() >= 2),
        "路径缺少顶点",
    )?;
    Ok(result)
}
fn outline(n: &V) -> Result<(Vec<Contour>, V)> {
    let ty = text(&n["type"]);
    if !matches!(ty, "core.shape" | "core.ellipse" | "core.vector") && !ty.starts_with("core.lib-")
    {
        return Err(unsupported());
    }
    // Use the same local outline as the renderer, including rounded
    // corners on library paths. Skip the offset copies of a shadow.
    let parts = drawing::node_parts(n)?;
    let mut ink = array(&parts)
        .iter()
        .filter(|p| p.get("shadowOpacity").is_none());
    let part = ink.next().ok_or_else(unsupported)?.clone();
    if ink.next().is_some() {
        return Err(unsupported());
    }
    let curves = match text(&part["kind"]) {
        "rect" => vec![rectangle(
            ["x", "y", "w", "h"].map(|k| real(&part[k])),
            real(&part["r"]),
        )],
        "ellipse" => vec![ellipse(frame(n))],
        "path" => parse(text(&part["d"]))?,
        _ => return Err(unsupported()),
    };
    Ok((curves, part))
}

/// Return board coordinates only. Controls belong to the segment ending at
/// the indexed anchor. The midpoint controls split the incoming segment.
pub fn handles(n: &V) -> Result<V> {
    let (curves, _) = outline(n)?;
    let m = transform::matrix(n);
    let at = |p: Point| transform::apply(m, p).map(round);
    let mut out = vec![];
    for c in curves {
        for (i, k) in c.points.iter().enumerate() {
            let controls = k.controls.iter().map(|p| at(*p)).collect::<Vec<_>>();
            let mut data = json!({"p":at(k.p),"controls":controls,"removable":c.points.len()>if c.closed{3}else{2}});
            if let Some(prev) = c.prev(i) {
                data["prev"] = json!(at(prev));
                data["mid"] = json!(at(k.split(prev).0.p));
            }
            out.push(data);
        }
    }
    Ok(out.into())
}
pub fn edit(n: &mut V, op: &V) -> Result<()> {
    keys(op, "op id action index control delta")?;
    let mut index = op["index"]
        .as_u64()
        .filter(|i| *i < MAX_ANCHORS as u64)
        .ok_or_else(unsupported)? as usize;
    let (mut curves, paint) = outline(n)?;
    let count: usize = curves.iter().map(|c| c.points.len()).sum();
    ensure(
        index < count && (op["action"] != "insert" || count < MAX_ANCHORS),
        "顶点索引或数量无效",
    )?;
    let m = transform::matrix(n);
    for c in &mut curves {
        if index < c.points.len() {
            c.modify(index, op, m)?;
            break;
        }
        index -= c.points.len();
    }
    let [x, y, w, h] = frame(n);
    // Expand the frame when a handle crosses an edge. Recenter through the
    // old affine map so stationary anchors stay fixed even after rotation.
    let (mut a, mut b, mut u, mut v) = (x, y, x + w, y + h);
    for k in curves.iter().flat_map(|s| &s.points) {
        for &[px, py] in k.controls.iter().chain(std::iter::once(&k.p)) {
            a = a.min(px);
            b = b.min(py);
            u = u.max(px);
            v = v.max(py);
        }
    }
    let [cx, cy] = transform::apply(m, [(a + u) / 2., (b + v) / 2.]);
    let (w, h) = (round(u - a), round(v - b));
    let mut path = String::new();
    for c in &curves {
        let mut write_segment = |cmd: char, controls: &[Point], p: &Point| {
            path.push(cmd);
            for &[px, py] in controls.iter().chain(std::iter::once(p)) {
                write!(path, " {} {}", round(px - a), round(py - b)).unwrap();
            }
            path.push(' ');
        };
        let first = &c.points[0];
        write_segment('M', &[], &first.p);
        for k in c.points[1..]
            .iter()
            .chain((c.closed && !first.controls.is_empty()).then_some(first))
        {
            let cmd = match k.controls.len() {
                1 => 'Q',
                2 => 'C',
                _ => 'L',
            };
            write_segment(cmd, &k.controls, &k.p);
        }
        if c.closed {
            path.push_str("Z ");
        }
    }
    let scale = n["overrides"]["printScale"].as_f64().unwrap_or(1.);
    let sw = if n["type"] == "core.vector" {
        real(&n["params"]["sw"])
    } else {
        (real(&paint["sw"]) / scale).min(20.)
    };
    let (fill, stroke) = (color(&paint["fill"]), color(&paint["stroke"]));
    if n["type"] != "core.vector" {
        if fill {
            n["overrides"]["fill"] = paint["fill"].clone();
        }
        if stroke {
            n["overrides"]["accent"] = paint["stroke"].clone();
        }
        if n.get("lockAspect").is_none() && transform::constrained(n) {
            n["lockAspect"] = true.into();
        }
        if let Some(style) = n["overrides"].as_object_mut() {
            style.remove("radiusMm");
        }
    }
    n["type"] = "core.vector".into();
    n["params"] = json!({"d":path.trim_end(),"w":w,"h":h,"sw":sw,"fill":fill,"stroke":stroke});
    n["frameMm"] = json!({"x":round(cx-w/2.),"y":round(cy-h/2.),"w":w,"h":h});
    vector::validate(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_cubic_and_grow_rotated_bounds() {
        let mut n = json!({"type":"core.ellipse","id":"test","params":{"shape":"ellipse"},"frameMm":{"x":20,"y":15,"w":12,"h":8},"rotationDeg":90,"overrides":{"fill":"#AABB11"}});
        let original = handles(&n).unwrap();
        assert_eq!(array(&original).len(), 4);
        edit(&mut n, &json!({"action":"insert","index":2})).unwrap();
        let next = handles(&n).unwrap();
        assert_eq!(array(&next).len(), 5);
        assert_eq!(next[2]["p"], original[2]["mid"]);
        assert_eq!(array(&next[2]["controls"]).len(), 2);
        edit(&mut n, &json!({"action":"move","index":0,"delta":[3,0]})).unwrap();
        assert_eq!(n["frameMm"]["h"], 11.);
        let changed = handles(&n).unwrap();
        assert_eq!(changed[0]["p"], json!([33., 19.]));
        assert_eq!(changed[3]["p"], original[2]["p"]);
        assert_eq!(n["overrides"]["fill"], "#AABB11");
    }
}

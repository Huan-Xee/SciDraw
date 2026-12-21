//! Board-limited orthogonal routing. Preserve every explicit waypoint.
use super::*;
use std::{collections::HashMap, fmt::Write};
type Point = [f64; 2];

fn coord(n: &V, key: &str, dir: &str) -> Result<Point> {
    let list = ports(n)?;
    let p = array(&list)
        .iter()
        .find(|p| p["id"] == key && (p["direction"] == dir || p["direction"] == "both"))
        .ok_or_else(|| error("INVALID_PORT", "端口不存在或方向不匹配"))?;
    let [x, y, w, h] = frame(n);
    Ok(transform::apply(
        transform::matrix(n),
        [x + real(&p["at"][0]) * w, y + real(&p["at"][1]) * h],
    )
    .map(round))
}
pub fn endpoint(n: &V, key: &str, dir: &str) -> Result<V> {
    Ok(json!(coord(n, key, dir)?.map(number)))
}

fn hits([x, y]: Point, [u, v]: Point, [left, top, w, h]: [f64; 4]) -> bool {
    if y == v {
        y > top && y < top + h && x.min(u) < left + w && x.max(u) > left
    } else {
        x > left && x < left + w && y.min(v) < top + h && y.max(v) > top
    }
}

fn points(doc: &V, e: &V) -> Result<Vec<Point>> {
    let lookup = |k: &V| array(&doc["nodes"]).iter().find(|n| n["id"] == *k);
    let from = &e["from"];
    let to = &e["to"];
    let (Some(f), Some(t)) = (lookup(&from[0]), lookup(&to[0])) else {
        return Err(error("INVALID_PORT", "连线端点不存在或自连"));
    };
    let obs: Vec<_> = array(&doc["nodes"])
        .iter()
        .filter(|n| n["id"] != from[0] && n["id"] != to[0])
        .map(transform::visual_frame)
        .collect();
    solve(doc, e, f, t, &obs)
}

/// Cache only the coordinates of a visible connection. Keep a typed route so
/// the canvas can compare it before constructing either JSON or SVG paths.
#[derive(PartialEq)]
pub struct EdgeRoute(Vec<Point>);
impl EdgeRoute {
    pub fn points(&self) -> &[Point] {
        &self.0
    }
    pub fn endpoints(&self) -> [Point; 2] {
        [self.0[0], self.0[self.0.len() - 1]]
    }

    pub fn parts(&self, edge: &V) -> V {
        arrow_parts(edge, &self.0)
    }
}

/// A non-incident object can obstruct a path or uncover a shorter route.
/// Check all edges against one index and reuse the scratch obstacle list.
/// Keep document order, including the first 64 fallback lanes.
pub fn board_routes(doc: &V) -> Result<Vec<EdgeRoute>> {
    let edges = array(&doc["edges"]);
    if edges.is_empty() {
        return Ok(vec![]);
    }
    let nodes = array(&doc["nodes"]);
    let indices: HashMap<_, _> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (text(&n["id"]), i))
        .collect();
    let frames: Vec<_> = nodes.iter().map(transform::visual_frame).collect();
    let mut obstacles = Vec::with_capacity(nodes.len());
    let mut paths = Vec::with_capacity(edges.len());
    for edge in edges {
        let lookup = |k| {
            indices
                .get(text(&edge[k][0]))
                .copied()
                .ok_or_else(|| error("INVALID_PORT", "连线端点不存在或自连"))
        };
        let (from, to) = (lookup("from")?, lookup("to")?);
        let (first, second) = (from.min(to), from.max(to));
        if first == second {
            return Err(error("INVALID_PORT", "连线端点不存在或自连"));
        }
        obstacles.clear();
        obstacles.extend_from_slice(&frames[..first]);
        obstacles.extend_from_slice(&frames[first + 1..second]);
        obstacles.extend_from_slice(&frames[second + 1..]);
        paths.push(EdgeRoute(solve(
            doc,
            edge,
            &nodes[from],
            &nodes[to],
            &obstacles,
        )?));
    }
    Ok(paths)
}

fn solve(doc: &V, e: &V, f: &V, t: &V, obs: &[[f64; 4]]) -> Result<Vec<Point>> {
    if f["id"] == t["id"] {
        return Err(error("INVALID_PORT", "连线端点不存在或自连"));
    }
    let start = coord(f, text(&e["from"][1]), "out")?;
    let end = coord(t, text(&e["to"][1]), "in")?;
    let board = &doc["boards"][0];
    let width = real(&board["widthMm"]);
    let height = real(&board["heightMm"]);
    let scale = e["printScale"].as_f64().unwrap_or(1.);
    let free = |p: &[Point]| {
        p.iter()
            .all(|[x, y]| (0.0..=width).contains(x) && (0.0..=height).contains(y))
            && p.windows(2)
                .all(|s| !obs.iter().any(|r| hits(s[0], s[1], *r)))
    };
    let mut out = vec![start];
    let mut a = start;
    let manual = array(&e["points"]);
    for z in manual
        .iter()
        .map(|p| [real(&p[0]), real(&p[1])])
        .chain([end])
    {
        let [x, y] = a;
        let [u, v] = z;
        let mid = round((x + u) / 2.);
        let mut candidates = Vec::<Vec<Point>>::with_capacity(5);
        if u < x && manual.is_empty() {
            let [_, fy, _, fh] = transform::visual_frame(f);
            let [_, ty, _, th] = transform::visual_frame(t);
            let by = (fy + fh).max(ty + th) + 4. * scale;
            let gap = 3. * scale;
            candidates.push(vec![
                a,
                [x + gap, y],
                [x + gap, by],
                [u - gap, by],
                [u - gap, v],
                z,
            ]);
        }
        if x == u || y == v {
            candidates.push(vec![a, z])
        }
        candidates.extend([
            vec![a, [mid, y], [mid, v], z],
            vec![a, [u, y], z],
            vec![a, [x, v], z],
        ]);
        let lanes = obs
            .iter()
            .take(64)
            .flat_map(|[_, oy, _, h]| [oy - 2. * scale, oy + h + 2. * scale])
            .map(|j| vec![a, [x, j], [u, j], z]);
        let choice = candidates
            .into_iter()
            .chain(lanes)
            .find(|c| free(c))
            .ok_or_else(|| {
                let mut err = error(
                    "LAYOUT_BLOCKED",
                    "连线路径被挡住，请移动障碍、调整折点或增加画板空间",
                );
                err["objectId"] = e["id"].clone();
                err
            })?;
        for p in choice.into_iter().skip(1) {
            if out.last() != Some(&p) {
                out.push(p)
            }
        }
        a = z;
    }
    if out.len() < 2 {
        return Err(error("LAYOUT_BLOCKED", "端点重合"));
    }
    Ok(out)
}
pub fn route(d: &V, e: &V) -> Result<V> {
    Ok(V::Array(
        points(d, e)?
            .into_iter()
            .map(|p| json!(p.map(number)))
            .collect(),
    ))
}
pub fn edge_parts(d: &V, e: &V) -> Result<V> {
    Ok(arrow_parts(e, &points(d, e)?))
}
fn arrow_parts(e: &V, pts: &[Point]) -> V {
    let [x, y] = pts[pts.len() - 1];
    let [u, v] = pts[pts.len() - 2];
    let sign = |x: f64| if x == 0. { 0. } else { x.signum() };
    let scale = e["printScale"].as_f64().unwrap_or(1.);
    let width = e["strokePt"].as_f64().map_or(0.36 * scale, |pt| pt * PT);
    // Keep the original arrowhead for ordinary strokes, but don't let a
    // thick line hide the head completely.
    let head = scale.max(width);
    let dx = sign(x - u) * head;
    let dy = sign(y - v) * head;
    let fill = e["color"].as_str().unwrap_or(INK);
    let mut path = String::new();
    for (i, [a, b]) in pts.iter().enumerate() {
        let op = if i == 0 { "M" } else { " L" };
        write!(path, "{op} {a} {b}").unwrap();
    }
    let arrow = format!(
        "M {x} {y} L {} {} L {} {} Z",
        x - 2. * dx + dy,
        y - 2. * dy - dx,
        x - 2. * dx - dy,
        y - 2. * dy + dx
    );
    json!([
        {"kind":"path","d":path,"stroke":fill,"sw":width,"fill":"none","id":e["id"]},
        {"kind":"path","d":arrow,"fill":fill,"id":e["id"]}
    ])
}

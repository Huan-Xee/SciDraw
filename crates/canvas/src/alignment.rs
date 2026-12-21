//! Screen capture thresholds are in logical pixels. Positions, intervals and
//! the snapping grid stay in millimetres, including during multi-selection.
use crate::{array, num, round, V};
use serde::Serialize;
use serde_json::json;
const EPS: f64 = 1e-8;
#[derive(Clone, Copy, Serialize, Debug)]
pub(super) struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
impl From<&V> for Rect {
    fn from(v: &V) -> Self {
        Self {
            x: num(&v["x"]),
            y: num(&v["y"]),
            w: num(&v["w"]),
            h: num(&v["h"]),
        }
    }
}
#[derive(Clone, Copy)]
struct Interval {
    a: f64,
    b: f64,
    lo: f64,
    hi: f64,
}
impl Rect {
    pub(super) fn visual(n: &V) -> Self {
        let [x, y, w, h] = scidraw_geometry::transform::visual_frame(n);
        Self { x, y, w, h }
    }
    fn project(self, x: bool) -> Interval {
        let Self { x: a, y: b, w, h } = self;
        if x {
            Interval {
                a,
                b: a + w,
                lo: b,
                hi: b + h,
            }
        } else {
            Interval {
                a: b,
                b: b + h,
                lo: a,
                hi: a + w,
            }
        }
    }
    fn extend(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Self {
            x,
            y,
            w: (self.x + self.w).max(other.x + other.w) - x,
            h: (self.y + self.h).max(other.y + other.h) - y,
        }
    }
}
pub(super) fn bounds(frames: impl IntoIterator<Item = Rect>) -> Option<Rect> {
    frames.into_iter().reduce(Rect::extend)
}
pub(super) fn selected(n: &V, ids: &V) -> bool {
    array(ids).contains(&n["id"])
}
pub(super) fn movable(n: &V, ids: &V) -> bool {
    selected(n, ids) && n["locks"]["position"] != true
}
pub(super) fn selection(doc: &V, ids: &V, only_movable: bool) -> Option<Rect> {
    bounds(
        array(&doc["nodes"])
            .iter()
            .filter(|n| selected(n, ids) && (!only_movable || n["locks"]["position"] != true))
            .map(Rect::visual),
    )
}

struct Candidate {
    delta: f64,
    priority: u8,
    guide: V,
}
fn solve(x: bool, frame: Rect, rest: &[Rect], doc: &V, radius: f64) -> Option<Candidate> {
    let page = &doc["boards"][0];
    let axis = if x { "x" } else { "y" };
    let (w, h) = (num(&page["widthMm"]), num(&page["heightMm"]));
    let (limit, extent) = if x { (w, h) } else { (h, w) };
    let m = frame.project(x);
    let length = m.b - m.a;
    let mid = m.a + length / 2.;
    let mut best: Option<Candidate> = None;
    let mut offer = |delta: f64, priority: u8, guide: V| {
        let dist = delta.abs();
        if dist > radius + EPS || m.a + delta < -EPS || m.b + delta > limit + EPS {
            return;
        }
        if best.as_ref().is_none_or(|b| {
            dist < b.delta.abs() - EPS
                || ((dist - b.delta.abs()).abs() <= EPS && priority < b.priority)
        }) {
            best = Some(Candidate {
                delta,
                priority,
                guide,
            });
        }
    };
    // Ruler guides can anchor either edge or the midpoint. The same logical
    // pixel threshold, bounds check and Option bypass apply at every zoom.
    for guide in array(&doc["guides"]).iter().filter(|g| g["axis"] == axis) {
        let at = num(&guide["mm"]);
        for offset in [m.a, mid, m.b] {
            if (at - offset).abs() <= radius + EPS {
                offer(
                    at - offset,
                    0,
                    json!({"axis":axis,"kind":"align","at":at,"center":false,"board":true,"reference":true}),
                );
            }
        }
    }
    let refs: Vec<_> = rest.iter().map(|r| r.project(x)).collect();
    let mut line = |at: f64, offset: f64, priority: u8, center: bool| {
        if (at - offset).abs() <= radius + EPS {
            offer(
                at - offset,
                priority,
                json!({"axis":axis,"kind":"align","at":at,"center":center,"board":priority>=4}),
            )
        }
    };
    line(0., m.a, 5, false);
    line(limit, m.b, 5, false);
    line(limit / 2., mid, 4, true);
    let (mut left, mut right) = (vec![], vec![]);
    for r in &refs {
        line((r.a + r.b) / 2., mid, 1, true);
        line(r.a, m.a, 2, false);
        line(r.b, m.b, 2, false);
        line(r.a, m.b, 3, false);
        line(r.b, m.a, 3, false);
        if r.hi.min(m.hi) - r.lo.max(m.lo) > EPS {
            if r.b <= m.a + EPS {
                left.push(*r)
            }
            if r.a >= m.b - EPS {
                right.push(*r)
            }
        }
    }
    left.sort_by(|u, v| v.b.total_cmp(&u.b));
    right.sort_by(|u, v| u.a.total_cmp(&v.a));
    let mut gap = |a: Interval, b: Interval, delta: f64, ranges: [[f64; 2]; 2]| {
        let size = ranges[0][1] - ranges[0][0];
        if size <= EPS
            || delta.abs() > radius + EPS
            || a.hi.min(b.hi).min(m.hi) <= a.lo.max(b.lo).max(m.lo)
        {
            return;
        }
        offer(
            delta,
            0,
            json!({"axis":axis,"kind":"gap","size":round(size),"ranges":ranges,"extent":extent,
            "lo":a.lo.min(b.lo).min(m.lo),"hi":a.hi.max(b.hi).max(m.hi)}),
        )
    };
    if let (Some(l), Some(r)) = (left.first(), right.first()) {
        let start = l.b + (r.a - l.b - length) / 2.;
        gap(*l, *r, start - m.a, [[l.b, start], [start + length, r.a]])
    }
    if let [l, ll, ..] = left.as_slice() {
        let start = l.b + (l.a - ll.b);
        if right.first().is_none_or(|r| start + length <= r.a + EPS) {
            gap(*ll, *l, start - m.a, [[ll.b, l.a], [l.b, start]])
        }
    }
    if let [r, rr, ..] = right.as_slice() {
        let end = r.a - (rr.a - r.b);
        if left.first().is_none_or(|l| end - length >= l.b - EPS) {
            gap(*r, *rr, end - m.b, [[end, r.a], [r.b, rr.a]])
        }
    }
    let mut best = best?;
    let g = &mut best.guide;
    if g["kind"] == "align" {
        let at = num(&g["at"]);
        let (mut lo, mut hi) = if g["board"] == true {
            (0., extent)
        } else {
            (f64::INFINITY, f64::NEG_INFINITY)
        };
        for r in refs {
            let hit = if g["center"] == true {
                ((r.a + r.b) / 2. - at).abs() < EPS
            } else {
                (r.a - at).abs() < EPS || (r.b - at).abs() < EPS
            };
            if hit {
                lo = lo.min(r.lo);
                hi = hi.max(r.hi)
            }
        }
        g["lo"] = lo.into();
        g["hi"] = hi.into();
    }
    Some(best)
}
fn grid(value: f64, step: f64, limit: f64) -> Option<f64> {
    if step <= 0. || limit < -EPS || value < -step / 2. || value > limit + step / 2. + EPS {
        return None;
    }
    let index = ((value + EPS) / step + 0.5).floor();
    Some(round(
        index.min(((limit + EPS) / step).floor()).max(0.) * step,
    ))
}
pub(super) fn point(x: f64, y: f64, step: f64, b: &V) -> [f64; 2] {
    [
        grid(x, step, num(&b["widthMm"])).unwrap_or(x),
        grid(y, step, num(&b["heightMm"])).unwrap_or(y),
    ]
}
fn snap(frame: Rect, rest: &[Rect], doc: &V, unit: f64, enabled: bool, step: f64) -> V {
    let page = &doc["boards"][0];
    let mut guides = vec![];
    let mut axes = vec![];
    let mut pos = |x, init: f64, limit| {
        if enabled {
            if let Some(best) = solve(x, frame, rest, doc, 6. / unit.max(0.001)) {
                guides.push(best.guide);
                return round(init + best.delta);
            }
        }
        if let Some(val) = grid(init, step, limit) {
            axes.push(if x { "x" } else { "y" });
            return val;
        }
        round(init)
    };
    let x = pos(true, frame.x, num(&page["widthMm"]) - frame.w);
    let y = pos(false, frame.y, num(&page["heightMm"]) - frame.h);
    for g in &mut guides {
        let m = Rect { x, y, ..frame }.project(g["axis"] == "x");
        g["lo"] = num(&g["lo"]).min(m.lo).into();
        g["hi"] = num(&g["hi"]).max(m.hi).into();
    }
    let mut result = json!({"x":x,"y":y,"guides":guides});
    if !axes.is_empty() {
        result["gridAxes"] = json!(axes)
    }
    result
}
pub(super) fn insert(doc: &V, f: Rect, unit: f64, enabled: bool, step: f64) -> V {
    if !enabled && step <= 0. {
        return json!({"x":f.x,"y":f.y,"guides":[]});
    }
    let rest: Vec<_> = array(&doc["nodes"]).iter().map(Rect::visual).collect();
    snap(f, &rest, doc, unit, enabled, step)
}
pub(super) fn movement(
    doc: &V,
    ids: &V,
    dx: f64,
    dy: f64,
    unit: f64,
    enabled: bool,
    step: f64,
) -> V {
    if !enabled && step <= 0. {
        return json!({"dx":dx,"dy":dy,"guides":[]});
    }
    let Some(group) = selection(doc, ids, true) else {
        return json!({"dx":0,"dy":0,"guides":[]});
    };
    let rest: Vec<_> = array(&doc["nodes"])
        .iter()
        .filter(|n| !movable(n, ids))
        .map(Rect::visual)
        .collect();
    let frame = Rect {
        x: group.x + dx,
        y: group.y + dy,
        ..group
    };
    let mut feedback = snap(frame, &rest, doc, unit, enabled, step);
    feedback["dx"] = round(num(&feedback["x"]) - group.x).into();
    feedback["dy"] = round(num(&feedback["y"]) - group.y).into();
    if let Some(map) = feedback.as_object_mut() {
        map.remove("x");
        map.remove("y");
    }
    feedback
}
pub(super) fn invoke(tag: &str, args: &V) -> V {
    match tag {
        "bounds" => json!(bounds(array(&args[0]).iter().map(Rect::from))),
        "point" => json!(point(
            num(&args[0][0]),
            num(&args[0][1]),
            num(&args[1]),
            &args[2]
        )),
        "insert" => insert(
            &args[0],
            Rect::from(&args[1]),
            num(&args[2]),
            args[3] != false,
            num(&args[4]),
        ),
        "move" => movement(
            &args[0],
            &args[1],
            num(&args[2]),
            num(&args[3]),
            num(&args[4]),
            args[5] != false,
            num(&args[6]),
        ),
        _ => V::Null,
    }
}

//! One coordinate system for the two approval previews. Compute the focus
//! from both revisions so a moved object doesn't look stationary.
use super::*;
use artwork::{escape, primitives};
use scidraw_geometry as g;
use std::{collections::HashMap, fmt::Write};

#[derive(Default)]
struct Bounds(Option<[f64; 4]>);
impl Bounds {
    fn point(&mut self, x: f64, y: f64) {
        let d = self.0.get_or_insert([x, y, x, y]);
        d[0] = d[0].min(x);
        d[1] = d[1].min(y);
        d[2] = d[2].max(x);
        d[3] = d[3].max(y);
    }
    fn view(&self, w: f64, h: f64) -> String {
        let [l, t, r, b] = self.0.unwrap_or([0., 0., w, h]);
        let pad = ((r - l).max(b - t) * 0.18).clamp(6., 30.);
        let x = (l - pad).max(0.);
        let y = (t - pad).max(0.);
        format!(
            "{} {} {} {}",
            round(x),
            round(y),
            round(w.min(r + pad) - x),
            round(h.min(b + pad) - y)
        )
    }
}

fn side(doc: &V, marks: &HashMap<&str, &str>, bounds: &mut Bounds) -> Result<String> {
    let mut out = String::new();
    let mut overlay = String::new();
    for (edge, route) in array(&doc["edges"]).iter().zip(g::board_routes(doc)?) {
        let parts = route.parts(edge);
        if let Some(class) = marks.get(text(&edge["id"])) {
            for &[x, y] in route.points() {
                bounds.point(x, y);
            }
            let d = escape(text(&parts[0]["d"]));
            write!(overlay,r#"<path class="{class}" d="{d}" opacity=".64" stroke-width="4" vector-effect="non-scaling-stroke"/>"#).unwrap();
        }
        primitives(&mut out, &parts);
    }
    let nodes: HashMap<_, _> = array(&doc["nodes"])
        .iter()
        .map(|n| (text(&n["id"]), n))
        .collect();
    for key in array(&doc["order"]).iter().map(text) {
        let n = nodes.get(key).ok_or_else(|| invalid("预览对象缺失"))?;
        primitives(&mut out, &g::node_parts(n)?);
        if let Some(class) = marks.get(key) {
            let f = &n["frameMm"];
            let (x, y, w, h) = (num(&f["x"]), num(&f["y"]), num(&f["w"]), num(&f["h"]));
            bounds.point(x, y);
            bounds.point(x + w, y + h);
            write!(overlay,r#"<rect class="{class}" x="{}" y="{}" width="{}" height="{}" rx=".7" stroke-width="2" vector-effect="non-scaling-stroke"/>"#,round(x-0.6),round(y-0.6),round(w+1.2),round(h+1.2)).unwrap();
        }
    }
    write!(out, r#"<g fill="none" class="change-marks">{overlay}</g>"#).unwrap();
    Ok(out)
}

pub fn compare(args: &V) -> Result<V> {
    let (prior, after, diff) = (&args[0], &args[1], &args[2]);
    let mut marks = HashMap::new();
    for kind in ["rerouted", "updated", "created", "deleted"] {
        for key in array(&diff[kind]) {
            marks.insert(text(key), kind);
        }
    }
    let mut bounds = Bounds::default();
    let left = side(prior, &marks, &mut bounds)?;
    let right = side(after, &marks, &mut bounds)?;
    let b = &prior["boards"][0];
    let (w, h) = (num(&b["widthMm"]), num(&b["heightMm"]));
    Ok(json!({"left":left,"right":right,"focus":bounds.view(w,h),"full":format!("0 0 {w} {h}")}))
}

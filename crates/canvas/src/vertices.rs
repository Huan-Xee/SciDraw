//! The handles are an editor-only overlay. The actual changes go through the
//! same geometry operation as native save, undo, redo and the live preview.
use super::*;
use scidraw_geometry as g;
use std::fmt::Write;

pub(super) fn overlay(n: &V, active: &V, unit: f64) -> Result<V> {
    let values = g::vertices::handles(n)?;
    let points = array(&values);
    let mut lines = String::new();
    let mut anchors = String::new();
    let mut handles = String::new();
    let mut inserts = String::new();
    let z = artwork::zoom(unit)?;
    for (i, v) in points.iter().enumerate() {
        let (x, y) = (num(&v["p"][0]), num(&v["p"][1]));
        let selected = active.as_u64() == Some(i as u64);
        let fill = if selected { "#2864E5" } else { "#ffffff" };
        let stroke = if selected { "#ffffff" } else { "#2864E5" };
        write!(anchors,r#"<circle data-vertex="{i}" cx="{x}" cy="{y}" r="{}" fill="{fill}" stroke="{stroke}" stroke-width="{}"/>"#,if selected {5.3*z}else{4.3*z},1.6*z).unwrap();
        if v.get("mid").is_none() {
            continue;
        }
        let [a, b] = [0, 1].map(|j| num(&v["prev"][j]));
        let [u, w] = [0, 1].map(|j| num(&v["mid"][j]));
        if (a - u).hypot(b - w) > 11. * z && (u - x).hypot(w - y) > 11. * z {
            write!(inserts,r##"<g transform="translate({u} {w}) scale({z})"><circle data-divide="{i}" r="5.5" stroke="#28736E" stroke-width="1.25" fill="#ECFDF9"/><path d="M -2.5 0 H 2.5 M 0 -2.5 V 2.5" stroke="#28736E" stroke-width="1.25" pointer-events="none"/></g>"##).unwrap();
        }
        let controls = array(&v["controls"]);
        for (j, p) in controls.iter().enumerate() {
            let (px, py) = (num(&p[0]), num(&p[1]));
            let (fx, fy) = if j == 0 { (a, b) } else { (x, y) };
            write!(lines,r##"<path d="M {fx} {fy} L {px} {py}" stroke="#C1802A" stroke-width="{z}" pointer-events="none"/>"##).unwrap();
            if controls.len() == 1 {
                write!(lines,r##"<path d="M {x} {y} L {px} {py}" stroke="#C1802A" stroke-width="{z}" pointer-events="none"/>"##).unwrap();
            }
            write!(handles,r##"<rect data-vertex="{i}" data-control="{j}" x="{}" y="{}" width="{}" height="{}" rx="{z}" fill="#FFC476" stroke="#724109" stroke-width="{z}"/>"##,px-3.5*z,py-3.5*z,7.*z,7.*z).unwrap();
        }
    }
    let selected = active.as_u64().and_then(|i| points.get(i as usize));
    Ok(json!({
        "markup":format!(r#"<g id="vertex-grips">{lines}{handles}{inserts}{anchors}</g>"#),
        "count":points.len(),
        "remove":selected.is_some_and(|p|p["removable"]==true),
        "canSplit":selected.is_some_and(|p|p.get("mid").is_some()),
        "curve":selected.is_some_and(|p|!array(&p["controls"]).is_empty()),
    }))
}
pub(super) fn drag(doc: &mut V, t: &V, step: f64, unit: f64) -> Result<V> {
    let page = doc["boards"][0].clone();
    let node = doc["nodes"]
        .as_array_mut()
        .and_then(|nodes| nodes.iter_mut().find(|n| n["id"] == t["key"]))
        .ok_or_else(|| invalid("图元不存在"))?;
    if ["position", "style", "params"]
        .iter()
        .any(|k| node["locks"][k] == true)
    {
        return Ok(V::Null);
    }
    let i = t["index"].as_u64().ok_or_else(|| invalid("顶点索引无效"))?;
    let points = g::vertices::handles(node)?;
    let knot = &points[i as usize];
    let mut op = json!({"op":"node.vertex","id":t["key"],"action":"move","index":i});
    let p = if let Some(j) = t["control"].as_u64() {
        op["control"] = j.into();
        &knot["controls"][j as usize]
    } else {
        &knot["p"]
    };
    if !p.is_array() {
        return Ok(V::Null);
    }
    let (mut dx, mut dy) = (num(&t["raw"]["dx"]), num(&t["raw"]["dy"]));
    if t["shift"] == true {
        if dx.abs() >= dy.abs() {
            dy = 0.;
        } else {
            dx = 0.;
        }
    }
    let [x, y] = [0, 1].map(|i| num(&p[i]));
    let mut at = alignment::point(x + dx, y + dy, step, &page);
    if t["shift"] == true && dx == 0. {
        at[0] = x;
    }
    if t["shift"] == true && dy == 0. {
        at[1] = y;
    }
    op["delta"] = json!([round(at[0] - x), round(at[1] - y)]);
    g::vertices::edit(node, &op)?;
    Ok(
        json!({"ops":[op],"vertices":overlay(node,&t["index"],unit)?,"point":at,"guides":[],"gridAxes":if step>0.{json!(["x","y"])}else{json!([])}}),
    )
}

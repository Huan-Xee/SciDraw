//! Convert semantic nodes and edges into ordered drawing primitives.
use super::*;
use formula::formula;
use std::collections::HashMap;

fn label(x: f64, y: f64, title: &str, size: f64, fill: &str, weight: f64) -> V {
    json!({"kind":"text","x":x,"y":y,"text":title,"size":size,"weight":number(weight),"anchor":"middle","fill":fill})
}
fn path(d: String, stroke: &str, sw: f64) -> V {
    json!({"kind":"path","d":d,"stroke":stroke,"sw":sw,"fill":"none"})
}

// The inspector controls the major stroke. Keep finer details (matrix grid
// lines, layered stencils) in proportion, and never outline a fill-only path.
pub(super) fn pen(parts: &mut [V], style: &V) -> Result<()> {
    let Some(pt) = style.get("strokePt") else {
        return Ok(());
    };
    ensure(stroke_pt(pt), "线宽应在 0.01 到 60 pt 之间")?;
    let major = parts.iter().map(|p| real(&p["sw"])).fold(0., f64::max);
    if major > 0. {
        for p in parts {
            let sw = real(&p["sw"]);
            if sw > 0. {
                p["sw"] = number(real(pt) * PT * (sw / major));
            }
        }
    }
    Ok(())
}

fn strip_captions(locale: &str, count: f64, recent: f64) -> (String, String, String) {
    let earlier = count - recent;
    let (first, last, total) = match locale {
        "en" => (
            format!("{earlier} earlier"),
            format!("{recent} recent"),
            "Target length",
        ),
        "fr" => (
            format!("{earlier} antérieurs"),
            format!("{recent} récents"),
            "Longueur cible",
        ),
        "ja" => (
            format!("過去 {earlier} 件"),
            format!("直近 {recent} 件"),
            "対象区間長",
        ),
        "de" => (
            format!("{earlier} frühere"),
            format!("{recent} aktuelle"),
            "Ziellänge",
        ),
        "es" => (
            format!("{earlier} anteriores"),
            format!("{recent} recientes"),
            "Longitud objetivo",
        ),
        "zh-Hant" => (
            format!("較早 {earlier} 項"),
            format!("最近 {recent} 項"),
            "目標段長",
        ),
        _ => (
            format!("较早 {earlier} 项"),
            format!("最近 {recent} 项"),
            "目标段长",
        ),
    };
    (first, last, format!("{total}  N = {count}"))
}

pub fn node_parts(n: &V) -> Result<V> {
    effects::decorate(n, raw_parts(n)?)
}

pub(crate) fn raw_parts(n: &V) -> Result<V> {
    // Frames and type sizes already use the final physical dimensions. Apply
    // printScale only to fixed offsets, strokes and radii. Computing paths in
    // the final frame avoids quantizing every glyph and Bézier point twice.
    let scale = n["overrides"]["printScale"].as_f64().unwrap_or(1.);
    ensure((0.01..=100.).contains(&scale), "版面比例无效")?;
    let ty = text(&n["type"]);
    if ty == "core.photo" {
        return photo::parts(n);
    }
    if ty == "core.chart" {
        return chart::parts(n);
    }
    if ty == "core.vector" {
        return vector::parts(n);
    }
    if ty.starts_with("core.lib-") {
        return library::parts(n);
    }
    let [x, y, w, h] = frame(n);
    let style = &n["overrides"];
    let p = &n["params"];
    let accent = style["accent"].as_str().unwrap_or(BLUE);
    let fg = style["ink"].as_str().unwrap_or(INK);
    let size = style["size"].as_f64().unwrap_or(8.) * PT;
    let mut parts = Vec::new();
    if let Some(snapshot) = n.get("snapshot") {
        parts.extend_from_slice(array(&snapshot["parts"]));
    } else {
        match ty {
            "core.strip" => {
                parts.extend(components::strip_parts(n, &V::Null)?);
                let count = real(&p["count"]);
                let light = real(&p["highlight"]);
                let b = w * (count - light) / count;
                let (earlier, recent, total) =
                    strip_captions(text(&p["labelLocale"]), count, light);
                if light > 0. {
                    let (near, far) = (-2. * scale, -4. * scale);
                    parts.push(path(
                        format!("M {b} {near} V {far} H {w} V {near}"),
                        accent,
                        0.26,
                    ));
                    parts.push(label(
                        (w + b) / 2.,
                        -6. * scale,
                        &recent,
                        size,
                        accent,
                        600.,
                    ));
                }
                if b > 0. {
                    parts.push(label(b / 2., -6. * scale, &earlier, size, GRAY, 500.));
                }
                parts.push(path(
                    format!(
                        "M 0 {} V {} H {w} V {}",
                        h + 2. * scale,
                        h + 4. * scale,
                        h + 2. * scale
                    ),
                    GRAY,
                    0.26,
                ));
                parts.push(label(w / 2., h + 9. * scale, &total, size, fg, 500.));
                parts.extend(formula(
                    &format!("S_{{1}} / {count}   +   S_{{2}} / {count}"),
                    w / 2.,
                    h + 18. * scale,
                    size * 1.16,
                    fg,
                )?);
            }
            "core.matrix" => {
                validate_params(n, None)?;
                let layers = real(&p["layers"]) as u32;
                let columns = real(&p["columns"]) as u32;
                let rows = real(&p["rows"]) as u32;
                let offset = w.min(h) * 0.075;
                let d = (layers - 1) as f64 * offset;
                for i in (0..layers).rev() {
                    let v = i as f64 * offset;
                    let fill = if i == 0 {
                        style["fill"].as_str().unwrap_or("#F7FAFF")
                    } else if i % 2 == 1 {
                        "#D6E4F5"
                    } else {
                        "#E8F0FB"
                    };
                    parts.push(json!({"kind":"rect","x":v,"y":d-v,"w":number(w-d),"h":number(h-d),"fill":fill,"stroke":accent,"sw":0.32,"r":0}));
                }
                for i in 1..columns {
                    parts.push(path(
                        format!("M {} {d} V {h}", i as f64 * (w - d) / columns as f64),
                        accent,
                        0.17,
                    ))
                }
                for i in 1..rows {
                    parts.push(path(
                        format!("M 0 {} H {}", d + i as f64 * (h - d) / rows as f64, w - d),
                        accent,
                        0.17,
                    ))
                }
            }
            "core.block" | "core.operator" => {
                if ty == "core.block" {
                    parts.push(json!({"kind":"rect","x":0,"y":0,"w":number(w),"h":number(h),
                    "fill":style["fill"].as_str().unwrap_or("#E6EFFB"),"stroke":accent,"sw":0.3,"r":0.9}));
                } else {
                    parts.push(
                        json!({"kind":"ellipse","x":0,"y":0,"w":number(w),"h":number(h),
                    "fill":style["fill"].as_str().unwrap_or("#ECF5F2"),"stroke":accent,"sw":0.32}),
                    );
                }
                parts.push(label(
                    w / 2.,
                    h / 2. + size * 0.35,
                    text(&p["title"]),
                    size,
                    fg,
                    500.,
                ));
            }
            "core.text" => parts.push(label(
                w / 2.,
                h / 2. + size * 0.35,
                text(&p["text"]),
                size,
                fg,
                style["weight"].as_f64().unwrap_or(400.),
            )),
            "core.math" if p.get("tex").is_some() => {
                return formula::tex::draw(n, size, fg);
            }
            "core.math" => parts.extend(formula(
                text(&p["text"]),
                w / 2.,
                h / 2. + size * 0.3,
                size,
                fg,
            )?),
            _ => parts.push(
                json!({"kind":p["shape"],"x":0,"y":0,"w":number(w),"h":number(h),
            "fill":style["fill"].as_str().unwrap_or("#EDF3FA"),"stroke":accent,"sw":0.32}),
            ),
        }
    }
    for part in &mut parts {
        ensure(part.is_object(), "快照图元无效")?;
        if part["kind"] == "text" && ty != "core.math" {
            if let Some(weight) = style.get("weight") {
                part["weight"] = weight.clone();
            }
        }
        if scale != 1. {
            for key in ["sw", "r"] {
                if let Some(value) = part[key].as_f64() {
                    part[key] = number(value * scale);
                }
            }
        }
        if part["kind"] == "path" {
            part["d"] = V::from(paths::transform(text(&part["d"]), x, y, 1., 1.)?);
        } else {
            part["x"] = number(round(real(&part["x"]) + x));
            part["y"] = number(round(real(&part["y"]) + y));
        }
        part["id"] = n["id"].clone();
    }
    pen(&mut parts, style)?;
    Ok(V::Array(parts))
}
pub fn scene(d: &V) -> Result<V> {
    let board = &d["boards"][0];
    let mut parts = vec![];
    let mut push = |v: V| -> Result<()> {
        if let V::Array(a) = v {
            parts.extend(a)
        }
        ensure(parts.len() <= 50000, "图形数量超出限制")
    };
    for e in array(&d["edges"]) {
        push(edge_parts(d, e)?)?;
    }
    let nodes: HashMap<_, _> = array(&d["nodes"])
        .iter()
        .map(|n| (text(&n["id"]), n))
        .collect();
    for id in array(&d["order"]) {
        let n = nodes.get(text(id)).ok_or_else(|| invalid("绘制顺序无效"))?;
        push(node_parts(n)?)?;
    }
    let mut scene = json!({"width":board["widthMm"],"height":board["heightMm"]});
    scene["parts"] = V::Array(parts);
    Ok(scene)
}

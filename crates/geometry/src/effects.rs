//! Physical-unit appearance attributes. There is no input SVG or executable
//! filter language. The only payloads sent to exporters are typed primitives.
use super::*;
use transform::{matrix, IDENTITY};

pub const FIELDS: [&str; 4] = ["radiusMm", "opacity", "gradient", "shadow"];

pub fn supports(n: &V, key: &str) -> bool {
    let ty = text(&n["type"]);
    if n.get("snapshot").is_some() || !ty.starts_with("core.") {
        return false;
    }
    match key {
        "opacity" => true,
        "radiusMm" => {
            n["params"]["shape"] == "rect"
                || matches!(
                    ty,
                    "core.block"
                        | "core.lib-square"
                        | "core.lib-round-rect"
                        | "core.lib-rounded-square"
                )
        }
        "gradient" => {
            matches!(
                ty,
                "core.block"
                    | "core.shape"
                    | "core.operator"
                    | "core.matrix"
                    | "core.ellipse"
                    | "core.strip"
            ) || ty == "core.vector" && n["params"]["fill"] == true
                || ty.starts_with("core.lib-")
        }
        "shadow" => !matches!(ty, "core.photo" | "core.chart"),
        _ => false,
    }
}
pub fn controls(n: &V) -> V {
    let [_, _, w, h] = frame(n);
    let r = match text(&n["type"]) {
        "core.block" => 0.9 * n["overrides"]["printScale"].as_f64().unwrap_or(1.),
        "core.lib-round-rect" => w.min(h) * 0.17,
        "core.lib-rounded-square" => w.min(h) * 0.2,
        _ => 0.,
    };
    json!({"radius":if supports(n,"radiusMm"){Some(n["overrides"]["radiusMm"].as_f64().unwrap_or(round(r)))}else{None},
       "maxRadius":round(w.min(h)/2.),"opacity":supports(n,"opacity"),"shadow":supports(n,"shadow"),"gradient":supports(n,"gradient")})
}
pub fn valid(key: &str, v: &V) -> bool {
    match key {
        "opacity" => num(v, 0., 1.),
        "radiusMm" => num(v, 0., 500.),
        "gradient" => {
            keys(v, "end angle").is_ok() && color(&v["end"]) && num(&v["angle"], -360., 360.)
        }
        "shadow" => {
            keys(v, "x y color opacity").is_ok()
                && color(&v["color"])
                && num(&v["x"], -50., 50.)
                && num(&v["y"], -50., 50.)
                && num(&v["opacity"], 0., 1.)
        }
        _ => false,
    }
}
pub fn valid_transform(n: &V) -> bool {
    num(&n["rotationDeg"], -360., 360.)
        && n.get("skewDeg").is_none_or(|v| num(v, -65., 65.))
        && ["flipX", "flipY", "lockAspect"]
            .iter()
            .all(|k| n.get(k).is_none_or(V::is_boolean))
}
fn gradient(n: &V, value: &V) -> V {
    let [x, y, w, h] = frame(n);
    let (s, c) = real(&value["angle"]).to_radians().sin_cos();
    let extent = (c.abs() * w + s.abs() * h) / 2.;
    let (u, v) = (x + w / 2., y + h / 2.);
    let axis = [
        u - c * extent,
        v - s * extent,
        u + c * extent,
        v + s * extent,
    ];
    json!({"end":value["end"],"axis":axis})
}
pub(crate) fn decorate(n: &V, mut parts: V) -> Result<V> {
    let m = matrix(n);
    let style = &n["overrides"];
    if m == IDENTITY && !FIELDS.iter().any(|key| style.get(key).is_some()) {
        return Ok(parts);
    }
    let list = parts
        .as_array_mut()
        .ok_or_else(|| invalid("图元列表无效"))?;
    let grad = style.get("gradient").map(|g| gradient(n, g));
    let opacity = style["opacity"].as_f64().unwrap_or(1.);
    let shadow = &style["shadow"];
    let mut silhouettes = Vec::new();
    for part in list.iter_mut() {
        if m != IDENTITY {
            part["matrix"] = json!(m);
        }
        if opacity < 1. {
            part["opacity"] = number(opacity);
        }
        if part["kind"] == "path"
            && style.get("radiusMm").is_some()
            && supports(n, "radiusMm")
            && text(&n["type"]).starts_with("core.lib-")
        {
            let [x, y, w, h] = frame(n);
            let (sx, sy) = if n["type"] == "core.lib-round-rect" {
                (w / 120., h / 70.)
            } else {
                (w / 80., h / 80.)
            };
            part["kind"] = "rect".into();
            part.as_object_mut().unwrap().remove("d");
            for (key, value) in [
                ("x", x + sx),
                ("y", y + sy),
                ("w", w - 2. * sx),
                ("h", h - 2. * sy),
            ] {
                part[key] = number(value);
            }
        }
        if part["kind"] == "rect" {
            if let Some(radius) = style["radiusMm"].as_f64() {
                part["r"] = number(radius.min(real(&part["w"]).min(real(&part["h"])) / 2.));
            }
        }
        let label = part["kind"] == "text";
        if real(&shadow["opacity"]) > 0.
            && (!label || matches!(text(&n["type"]), "core.text" | "core.math"))
        {
            let mut copy = part.clone();
            let mut shifted = m;
            shifted[4] += real(&shadow["x"]);
            shifted[5] += real(&shadow["y"]);
            copy["matrix"] = json!(shifted);
            copy["shadowOpacity"] = shadow["opacity"].clone();
            for key in ["fill", "stroke"] {
                if color(&copy[key]) {
                    copy[key] = shadow["color"].clone();
                }
            }
            silhouettes.push(copy);
        }
        if let Some(g) = &grad {
            if !label && color(&part["fill"]) {
                part["gradient"] = g.clone();
            }
        }
    }
    if !silhouettes.is_empty() {
        silhouettes.append(list);
        *list = silhouettes;
    }
    Ok(parts)
}

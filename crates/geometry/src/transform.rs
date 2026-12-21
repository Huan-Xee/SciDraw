//! The editor, routing, preflight and exporters all use this same affine map.
//! Millimetres, positive y down, clockwise degrees. The frame is stored before
//! transformation. A flip precedes a horizontal shear, then a rotation.
use super::*;

pub type Matrix = [f64; 6];
pub const IDENTITY: Matrix = [1., 0., 0., 1., 0., 0.];

fn clean(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        0.
    } else {
        x
    }
}

pub fn matrix(n: &V) -> Matrix {
    let angle = real(&n["rotationDeg"]);
    let skew = real(&n["skewDeg"]);
    let sx = if n["flipX"] == true { -1. } else { 1. };
    let sy = if n["flipY"] == true { -1. } else { 1. };
    if angle == 0. && skew == 0. && sx == 1. && sy == 1. {
        return IDENTITY;
    }
    let (sin, cos) = angle.to_radians().sin_cos();
    let shear = skew.to_radians().tan();
    let (a, b, c, d) = (
        cos * sx,
        sin * sx,
        (cos * shear - sin) * sy,
        (sin * shear + cos) * sy,
    );
    let [x, y, w, h] = frame(n);
    let (u, v) = (x + w / 2., y + h / 2.);
    [a, b, c, d, u - a * u - c * v, v - b * u - d * v].map(clean)
}
pub fn apply([a, b, c, d, e, f]: Matrix, [x, y]: [f64; 2]) -> [f64; 2] {
    [a * x + c * y + e, b * x + d * y + f]
}
pub fn vector([a, b, c, d, _, _]: Matrix, [x, y]: [f64; 2]) -> [f64; 2] {
    [a * x + c * y, b * x + d * y]
}
pub fn inverse([a, b, c, d, e, f]: Matrix) -> Matrix {
    let det = a * d - b * c;
    [
        d / det,
        -b / det,
        -c / det,
        a / det,
        (c * f - d * e) / det,
        (b * e - a * f) / det,
    ]
}
pub fn bounds(m: Matrix, [x, y, w, h]: [f64; 4]) -> [f64; 4] {
    if m == IDENTITY {
        return [x, y, w, h];
    }
    let [u, v] = apply(m, [x + w / 2., y + h / 2.]);
    let width = m[0].abs() * w + m[2].abs() * h;
    let height = m[1].abs() * w + m[3].abs() * h;
    [u - width / 2., v - height / 2., width, height]
}
pub fn visual_frame(n: &V) -> [f64; 4] {
    bounds(matrix(n), frame(n))
}

/// Proportions are a property of the symbol, not a guess from its width
/// and height. A square flowchart box and a square icon behave differently.
/// Use the current frame ratio on existing artwork, including old projects.
pub fn constrained(n: &V) -> bool {
    if let Some(value) = n["lockAspect"].as_bool() {
        return value;
    }
    let ty = text(&n["type"]);
    let Some(slug) = ty.strip_prefix("core.lib-") else {
        return matches!(ty, "core.photo" | "core.operator" | "core.math")
            || !ty.starts_with("core.");
    };
    if matches!(
        slug,
        "circle"
            | "square"
            | "rounded-square"
            | "semi-circle"
            | "quarter-circle"
            | "sector"
            | "ring"
            | "double-circle"
            | "sphere"
            | "star"
            | "six-point-star"
            | "four-point-star"
            | "heart"
            | "moon"
            | "burst"
            | "map-pin"
            | "junction"
            | "or-junction"
            | "event-start"
            | "event-timer"
            | "gateway-parallel"
            | "gateway-exclusive"
            | "gateway-inclusive"
            | "arrow-circular"
            | "actor"
            | "control"
            | "boundary"
            | "initial"
            | "final"
            | "flow-final"
            | "entity-icon"
            | "pie-chart"
            | "donut-chart"
            | "radar"
            | "venn"
            | "venn-three"
    ) {
        return true;
    }
    let Some(c) = get(ty) else {
        return false;
    };
    let source = text(&c["source"]);
    // A cloud library can include layout boxes and connectors as well as
    // icons. The source family is more specific than its catalog group.
    if source.ends_with(" · 箭头")
        || source.ends_with(" · Connectors")
        || source.ends_with(" · Boxes")
    {
        return false;
    }
    if source.contains("Icons")
        || source.contains("图标")
        || source.contains("Events")
        || source.contains("Gateways")
    {
        return true;
    }
    match text(&c["group"]) {
        "数学" | "计算机与网络" => true,
        "科研" => !matches!(
            slug,
            "vector"
                | "tokens"
                | "sequence"
                | "bidirectional"
                | "recurrent"
                | "residual"
                | "activation-relu"
                | "activation-sigmoid"
                | "sine"
                | "pulse"
                | "triangle-wave"
                | "spectrum"
                | "axis"
        ),
        "通用" | "流程图" | "标注" | "箭头" | "软件建模" | "界面原型" | "图表" | "建筑与平面" =>
        {
            matches!(
                text(&c["label"]).to_ascii_lowercase().as_str(),
                "circle"
                    | "square"
                    | "pie"
                    | "donut"
                    | "ring"
                    | "圆形"
                    | "正方形"
                    | "actor"
                    | "or"
                    | "and"
                    | "summing junction"
                    | "on-page reference"
                    | "4 point star"
                    | "6 point star"
                    | "8 point star"
                    | "star"
                    | "heart"
                    | "sphere"
                    | "double circle"
                    | "double ellipse"
                    | "isometric square"
                    | "junction"
                    | "initial state"
                    | "final state"
                    | "activity final"
                    | "flow final"
            )
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ratio_follows_the_symbol_even_with_identical_dimensions() {
        for (ty, locked) in [
            ("core.lib-circle", true),
            ("core.lib-square", true),
            ("core.lib-flask", true),
            ("core.lib-plus", true),
            ("core.math", true),
            ("core.photo", true),
            ("core.operator", true),
            ("core.shape", false),
            ("core.ellipse", false),
            ("core.block", false),
            ("core.text", false),
            ("core.lib-round-rect", false),
            ("core.lib-arrow-right", false),
            ("core.lib-scale-bar", false),
            ("core.chart", false),
            ("core.lib-vector", false),
            ("core.lib-diamond", false),
        ] {
            let mut n = json!({"type":ty, "frameMm":{"x":1,"y":1,"w":20,"h":20}});
            assert_eq!(constrained(&n), locked, "{ty}");
            n["lockAspect"] = (!locked).into();
            assert_eq!(constrained(&n), !locked, "{ty}");
        }
        let mut checked = 0;
        for c in crate::library::items() {
            let expected = match (text(&c["source"]), text(&c["label"])) {
                ("通用", "Circle" | "Square" | "Actor") => true,
                ("通用", "Rectangle" | "Ellipse" | "Process") => false,
                ("IBM · Boxes" | "SAP · Connectors" | "AWS18 · 箭头", _) => false,
                ("iOS Icons" | "GMDL · 图标" | "BPMN 2.0 Events" | "BPMN 2.0 Gateways", _) => {
                    true
                }
                _ => continue,
            };
            checked += 1;
            assert_eq!(constrained(c), expected, "{} {}", c["source"], c["label"]);
        }
        assert!(checked > 150);
    }

    #[test]
    fn round_trip_and_ports() {
        let mut n =
            json!({"type":"core.shape","frameMm":{"x":10,"y":20,"w":30,"h":12},"rotationDeg":90});
        assert_eq!(visual_frame(&n), [19., 11., 12., 30.]);
        assert_eq!(endpoint(&n, "in", "in").unwrap(), json!([25, 11]));
        n["flipX"] = true.into();
        assert_eq!(endpoint(&n, "in", "in").unwrap(), json!([25, 41]));
        n["rotationDeg"] = (-17.25).into();
        n["skewDeg"] = 38.into();
        let m = matrix(&n);
        for p in [[0., 0.], [25., 26.], [112., -10.]] {
            assert_eq!(apply(inverse(m), apply(m, p)).map(round), p);
        }
    }
}

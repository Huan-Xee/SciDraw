//! Bridge the standard mxGraph styles. Only scalar, bounded values and
//! validated colors may cross this boundary. Local hints preserve properties
//! such as shear and the precise gradient angle when round-tripping.
use super::*;

fn direction(angle: f64) -> &'static str {
    ["east", "south", "west", "north"][((angle.rem_euclid(360.) / 90.).round() as usize) % 4]
}

pub(super) fn read(c: &Cell, node: &mut V, warnings: &mut Warnings) -> Res<()> {
    let number = |key: &str, default: f64, min: f64, max: f64| -> Res<f64> {
        let x = value(c.field(key), default)?;
        if !(min..=max).contains(&x) {
            return Err("图形变换无效".into());
        }
        Ok(x)
    };
    let angle = value(c.field("rotation"), 0.)?;
    if angle != 0. {
        node["rotationDeg"] = if angle.abs() <= 360. {
            angle
        } else {
            angle % 360.
        }
        .into();
    }
    for (flag, key) in [("flipH", "flipX"), ("flipV", "flipY")] {
        if matches!(c.field(flag), "1" | "true") {
            node[key] = true.into();
        }
    }
    if !c.field("scidrawSkew").is_empty() {
        node["skewDeg"] = number("scidrawSkew", 0., -65., 65.)?.into();
    }
    if c.field("aspect") == "fixed" {
        node["lockAspect"] = true.into();
    } else if c.field("scidrawLock") == "0" {
        node["lockAspect"] = false.into();
    }
    if !matches!(c.field("opacity"), "" | "default") {
        node["overrides"]["opacity"] = (number("opacity", 100., 0., 100.)? / 100.).into();
    }
    if g::effects::supports(node, "radiusMm") && !c.field("scidrawRadius").is_empty() {
        node["overrides"]["radiusMm"] = if c.field("rounded") == "0" {
            0.
        } else {
            number("scidrawRadius", 0., 0., 500.)?
        }
        .into();
    }
    if !matches!(c.field("gradientColor"), "" | "none" | "default") {
        if let Some(end) =
            color(c.field("gradientColor")).filter(|_| g::effects::supports(node, "gradient"))
        {
            let coarse = match c.field("gradientDirection") {
                "north" => 270.,
                "east" => 0.,
                "west" => 180.,
                _ => 90.,
            };
            let fine = number("scidrawAngle", coarse, -360., 360.)?;
            let angle = if direction(fine) == direction(coarse) {
                fine
            } else {
                coarse
            };
            node["overrides"]["gradient"] = json!({"end":end,"angle":angle});
        } else {
            warnings.insert("部分外观效果已简化");
        }
    }
    if c.field("shadow") == "1" && g::effects::supports(node, "shadow") {
        let x = number("scidrawShadowX", 1., -50., 50.)?;
        let y = number("scidrawShadowY", 1., -50., 50.)?;
        let opacity = number("scidrawShadowAlpha", 0.25, 0., 1.)?;
        let color = c.rgb("scidrawShadowColor", "#273D63", warnings);
        node["overrides"]["shadow"] = json!({"x":x,"y":y,"color":color,"opacity":opacity});
    }
    Ok(())
}

pub(super) fn write(n: &V, pen: &mut String) -> Res<()> {
    let style = &n["overrides"];
    if !g::effects::valid_transform(n)
        || g::effects::FIELDS
            .iter()
            .any(|k| style.get(k).is_some_and(|v| !g::effects::valid(k, v)))
    {
        return Err("图形变换无效".into());
    }
    if let Some(d) = n["rotationDeg"].as_f64().filter(|&x| x != 0.) {
        write!(pen, "rotation={d};").unwrap();
    }
    if let Some(d) = n["skewDeg"].as_f64() {
        write!(pen, "scidrawSkew={d};").unwrap();
    }
    if n["flipX"] == true {
        pen.push_str("flipH=1;");
    }
    if n["flipY"] == true {
        pen.push_str("flipV=1;");
    }
    if g::transform::constrained(n) {
        pen.push_str("aspect=fixed;");
    } else if n["lockAspect"] == false {
        pen.push_str("aspect=variable;scidrawLock=0;");
    }
    if let Some(alpha) = style["opacity"].as_f64() {
        write!(pen, "opacity={};", alpha * 100.).unwrap();
    }
    if let Some(radius) = style["radiusMm"].as_f64() {
        write!(
            pen,
            "rounded={};absoluteArcSize=1;arcSize={};scidrawRadius={radius};",
            usize::from(radius > 0.),
            2. * radius / PX
        )
        .unwrap();
    }
    let fill = &style["gradient"];
    if let (Some(end), Some(angle)) = (fill["end"].as_str(), fill["angle"].as_f64()) {
        write!(
            pen,
            "gradientColor={end};gradientDirection={};scidrawAngle={angle};",
            direction(angle)
        )
        .unwrap();
    }
    let s = &style["shadow"];
    if let Some(color) = s["color"].as_str() {
        write!(pen,"shadow=1;scidrawShadowX={};scidrawShadowY={};scidrawShadowAlpha={};scidrawShadowColor={color};",s["x"],s["y"],s["opacity"]).unwrap();
    }
    Ok(())
}

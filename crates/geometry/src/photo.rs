//! Crops and landmarks are fractions of the *upright* image. Calibration
//! always refers to original pixels, even if a smaller copy is embedded.
use super::*;

const CORNERS: [&str; 4] = ["tl", "tr", "bl", "br"];
type BoxMm = [f64; 4];

fn inset(p: &V) -> Result<Option<(BoxMm, BoxMm)>> {
    let inset = &p["inset"];
    if inset.is_null() {
        return Ok(None);
    }
    keys(inset, "crop zoom corner")?;
    let crop = &inset["crop"];
    let [x, y, w, h] = [0, 1, 2, 3].map(|i| real(&crop[i]));
    ensure(
        array(crop).len() == 4
            && array(crop).iter().all(|n| num(n, 0., 1.))
            && w >= 0.001
            && h >= 0.001
            && x + w <= 1.0000001
            && y + h <= 1.0000001
            && real(&p["pixels"][0]) * w >= 2.
            && real(&p["pixels"][1]) * h >= 2.,
        "请在照片内框选至少 2 × 2 像素的放大区域",
    )?;
    ensure(num(&inset["zoom"], 1.1, 20.), "放大倍数应在 1.1 到 20 之间")?;
    let zoom = real(&inset["zoom"]);
    let (dw, dh) = (w * zoom, h * zoom);
    ensure(
        dw <= 0.56 && dh <= 0.56,
        "放大图过大，请缩小选区或降低倍数，宽高应各占照片的 56% 以内",
    )?;
    let corner = text(&inset["corner"]);
    ensure(
        corner == "auto" || CORNERS.contains(&corner),
        "放大图位置无效",
    )?;
    let scale = text(&p["scale"]["corner"]);
    let mut best = None;
    let mut farthest = 0.;
    for k in CORNERS {
        if (corner != "auto" && corner != k) || scale == k {
            continue;
        }
        let left = if k.ends_with('l') { 0.027 } else { 0.973 - dw };
        let top = if k.starts_with('t') {
            0.034
        } else {
            0.966 - dh
        };
        if left + dw + 0.015 > x
            && left < x + w + 0.015
            && top + dh + 0.015 > y
            && top < y + h + 0.015
        {
            continue;
        }
        let distance = (left + dw / 2. - x - w / 2.).hypot(top + dh / 2. - y - h / 2.);
        if distance > farthest {
            best = Some(([x, y, w, h], [left, top, dw, dh]));
            farthest = distance;
        }
    }
    ensure(
        best.is_some(),
        "放大图与选区或比例尺重叠，请更换角落、缩小选区或降低倍数",
    )?;
    Ok(best)
}
fn dimensions(v: &V, max: u64) -> bool {
    array(v).len() == 2
        && array(v)
            .iter()
            .all(|n| n.as_u64().is_some_and(|d| (1..=max).contains(&d)))
}
fn fraction(p: &V) -> f64 {
    let s = &p["scale"];
    real(&s["length"]) / real(&s["perPixel"]) / real(&p["original"][0])
}
pub fn validate(n: &V) -> Result<()> {
    let p = &n["params"];
    keys(p, "key pixels original tone scale inset marks")?;
    ensure(
        text(&p["key"]).len() == 64
            && text(&p["key"])
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "无效照片标识",
    )?;
    ensure(
        dimensions(&p["pixels"], 4096) && dimensions(&p["original"], 100000),
        "照片像素尺寸无效",
    )?;
    let [ow, oh] = [0, 1].map(|i| real(&p["original"][i]));
    let [pw, ph] = [0, 1].map(|i| real(&p["pixels"][i]));
    ensure(
        pw <= ow
            && ph <= oh
            && (pw * oh - ph * ow).abs() <= ow + oh
            && (0.05..=20.).contains(&(ow / oh)),
        "照片尺寸与原始比例不符或过于狭长",
    )?;
    ensure(
        matches!(text(&p["tone"]), "light" | "dark"),
        "请选择黑色或白色标注",
    )?;
    let scale = &p["scale"];
    if !scale.is_null() {
        keys(scale, "perPixel unit length corner")?;
        ensure(
            num(&scale["perPixel"], 1e-12, 1e12)
                && num(&scale["length"], 1e-12, 1e12)
                && matches!(text(&scale["unit"]), "nm" | "µm" | "mm" | "cm" | "m")
                && CORNERS.contains(&text(&scale["corner"])),
            "请填写有效的原图像素标定、长度和单位",
        )?;
        ensure(
            (0.01..=0.46).contains(&fraction(p)),
            "比例尺应占原图宽度的 1% 至 46%，请核实每像素长度或修改比例尺长度",
        )?;
    }
    inset(p)?;
    ensure(
        p["marks"].is_array() && array(&p["marks"]).len() <= 12,
        "最多可添加 12 处标注",
    )?;
    for m in array(&p["marks"]) {
        keys(m, "x y text side")?;
        ensure(
            string(&m["text"], 32)
                && !text(&m["text"]).trim().is_empty()
                && num(&m["x"], 0., 1.)
                && num(&m["y"], 0., 1.)
                && matches!(text(&m["side"]), "left" | "right" | "above" | "below"),
            "标注须包含 1–32 字和图内位置",
        )?;
    }
    let [_, _, w, h] = frame(n);
    ensure(w >= 2. && h >= 2., "照片的宽高不能小于 2 mm")
}
fn rect([x, y, w, h]: BoxMm, fill: &str) -> V {
    json!({"kind":"rect","x":x,"y":y,"w":w,"h":h,"fill":fill})
}
fn path(d: String, color: &str, sw: f64) -> V {
    json!({"kind":"path","stroke":color,"fill":"none","sw":sw,"d":d})
}
fn line(a: [f64; 2], b: [f64; 2]) -> String {
    format!(
        "M {} {} L {} {}",
        round(a[0]),
        round(a[1]),
        round(b[0]),
        round(b[1])
    )
}
fn label(x: f64, y: f64, s: &str, u: f64, fg: &str) -> V {
    json!({"kind":"text","x":x,"y":y,"size":u,"fill":fg,"anchor":"middle","weight":600,"text":s})
}
fn width(s: &str) -> f64 {
    s.chars()
        .map(|c| if c.is_ascii() { 0.67 } else { 1. })
        .sum()
}
fn border(out: &mut Vec<V>, b: BoxMm, fg: &str, bg: &str, u: f64) {
    for (sw, ink) in [(0.36, bg), (0.18, fg)] {
        let mut r = rect(b, "none");
        r["stroke"] = ink.into();
        r["sw"] = (u * sw).into();
        out.push(r);
    }
}
fn image(p: &V, [x, y, w, h]: BoxMm, crop: BoxMm) -> V {
    json!({"kind":"image","key":p["key"],"pixels":p["pixels"],"crop":crop,"x":x,"y":y,"w":w,"h":h})
}
pub fn parts(n: &V) -> Result<V> {
    validate(n)?;
    let p = &n["params"];
    let style = &n["overrides"];
    let [fx, fy, fw, fh] = frame(n);
    let ratio = real(&p["original"][0]) / real(&p["original"][1]);
    let w = fw.min(fh * ratio);
    let h = w / ratio;
    let (x, y) = (fx + (fw - w) / 2., fy + (fh - h) / 2.);
    let to_mm = |[a, b, c, d]: BoxMm| [x + a * w, y + b * h, c * w, d * h];
    let u = (style["size"].as_f64().unwrap_or(8.5) * PT)
        .min(w / 22.)
        .min(h / 14.);
    let (fg, bg) = if p["tone"] == "dark" {
        ("#121923", "#FFFFFF")
    } else {
        ("#FFFFFF", "#121923")
    };
    // The style brush changes leaders and outlines. Their contrast stroke
    // follows the accent while the scale bar keeps the chosen text theme.
    let accent = style["accent"]
        .as_str()
        .filter(|_| color(&style["accent"]))
        .unwrap_or(fg);
    let channel = |i| u8::from_str_radix(&accent[i..i + 2], 16).unwrap() as u32;
    let outline = if channel(1) * 30 + channel(3) * 59 + channel(5) * 11 < 13500 {
        "#FFFFFF"
    } else {
        "#121923"
    };
    let mut base = image(p, [x, y, w, h], [0., 0., 1., 1.]);
    if let Some(data) = n.get("photoData") {
        base["data"] = data.clone();
    }
    let mut out = vec![base];
    if let Some((crop, dest)) = inset(p)? {
        let src = to_mm(crop);
        let dst = to_mm(dest);
        let endpoint = |r: BoxMm, other: BoxMm| {
            [0, 1].map(|i| {
                r[i] + if r[i] + r[i + 2] / 2. < other[i] + other[i + 2] / 2. {
                    r[i + 2]
                } else {
                    0.
                }
            })
        };
        let d = line(endpoint(src, dst), endpoint(dst, src));
        out.push(path(d.clone(), outline, u * 0.25));
        out.push(path(d, accent, u * 0.11));
        border(&mut out, src, accent, outline, u);
        out.push(rect(dst, bg));
        out.push(image(p, dst, crop));
        border(&mut out, dst, accent, outline, u);
        let caption = format!("{}×", real(&p["inset"]["zoom"]));
        let size = (u * 0.9)
            .min(dst[2] / (width(&caption) + 1.))
            .min(dst[3] / 3.2);
        if size >= u * 0.6 {
            let len = (width(&caption) + 0.9) * size;
            out.push(rect([dst[0], dst[1], len, 1.42 * size], bg));
            out.push(label(
                dst[0] + len / 2.,
                dst[1] + size * 1.05,
                &caption,
                size,
                fg,
            ));
        }
    }
    if !p["scale"].is_null() {
        let s = &p["scale"];
        let caption = format!("{} {}", real(&s["length"]), text(&s["unit"]));
        let len = w * fraction(p);
        let corner = text(&s["corner"]);
        let size = u.min(w * 0.44 / width(&caption));
        let card = (len.max(width(&caption) * size) + u * 1.2).min(w * 0.54);
        let left = if corner.ends_with('l') {
            x + 0.027 * w
        } else {
            x + 0.973 * w - card
        };
        let top = if corner.starts_with('t') {
            y + 0.034 * h
        } else {
            y + 0.966 * h - u * 2.25
        };
        let center = left + card / 2.;
        out.push(rect([left, top, card, u * 2.25], bg));
        out.push(label(center, top + u * 1.15, &caption, size, fg));
        // Retain the exact physical ratio. Do not round to display precision.
        out.push(rect([center - len / 2., top + 1.52 * u, len, 0.32 * u], fg));
    }
    for m in array(&p["marks"]) {
        let (tx, ty) = (x + w * real(&m["x"]), y + h * real(&m["y"]));
        let caption = text(&m["text"]);
        let size = u.min(0.58 * w / width(caption));
        let len = width(caption) * size + 1.25 * u;
        let (dx, dy) = match text(&m["side"]) {
            "left" => (-len / 2. - 4. * u, 0.),
            "right" => (len / 2. + 4. * u, 0.),
            "above" => (0., -5. * u),
            _ => (0., 5. * u),
        };
        let in_x = |pos: f64| pos >= x + len / 2. + 0.3 * u && pos <= x + w - len / 2. - 0.3 * u;
        let in_y = |pos: f64| pos >= y + u && pos <= y + h - u;
        let cx = if in_x(tx + dx) { tx + dx } else { tx - dx }
            .clamp(x + len / 2. + 0.3 * u, x + w - len / 2. - 0.3 * u);
        let cy = if in_y(ty + dy) { ty + dy } else { ty - dy }.clamp(y + u, y + h - u);
        let distance = (cx - tx).hypot(cy - ty).max(0.01);
        let (a, b) = ((cx - tx) / distance, (cy - ty) / distance);
        let mut d = line([cx, cy], [tx, ty]);
        for sign in [-1., 1.] {
            d.push(' ');
            d.push_str(&line(
                [tx, ty],
                [
                    tx + u * (a - sign * b * 0.48),
                    ty + u * (b + sign * a * 0.48),
                ],
            ));
        }
        out.push(path(d.clone(), outline, 0.44 * u));
        out.push(path(d, accent, 0.21 * u));
        out.push(rect([cx - len / 2., cy - 0.82 * u, len, 1.64 * u], bg));
        out.push(label(cx, cy + size * 0.34, caption, size, fg));
    }
    for part in &mut out {
        part["id"] = n["id"].clone();
    }
    drawing::pen(&mut out, style)?;
    Ok(V::Array(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> V {
        json!({"id":"m","type":"core.photo","frameMm":{"x":2,"y":3,"w":100,"h":80},"params":{
            "key":"e".repeat(64),"original":[4000,2000],"pixels":[1600,800],"tone":"light",
            "scale":{"perPixel":0.1,"unit":"µm","length":80.,"corner":"bl"},
            "inset":{"crop":[0.13,0.4,0.1,0.2],"zoom":2.5,"corner":"auto"},
            "marks":[{"x":0.8,"y":0.6,"side":"left","text":"标注"}]}})
    }
    #[test]
    fn calibrated_original_pixels_survive_resampling_and_resize() {
        let mut n = sample();
        for w in [100., 50.] {
            n["frameMm"]["w"] = w.into();
            let result = parts(&n).unwrap();
            let p = array(&result);
            assert_eq!(p[0]["h"], w / 2.);
            let zoom = p.iter().filter(|o| o["kind"] == "image").nth(1).unwrap();
            assert_eq!(zoom["w"], w * 0.25);
            assert!(p
                .iter()
                .any(|o| o["kind"] == "text" && o["text"] == "80 µm"));
            assert!(p
                .iter()
                .any(|o| o["kind"] == "rect" && o["w"] == w / 5. && o["fill"] == "#FFFFFF"));
        }
    }
    #[test]
    fn no_guessed_scale_or_concealed_roi() {
        let mut n = sample();
        n["params"]["scale"]["perPixel"] = 0.into();
        assert!(parts(&n).is_err());
        n["params"]["scale"] = V::Null;
        n["params"]["inset"]["crop"] = json!([0.03, 0.05, 0.1, 0.1]);
        n["params"]["inset"]["corner"] = "tl".into();
        assert!(parts(&n).is_err());
        n["params"]["inset"] = V::Null;
        n["params"]["marks"] = json!([]);
        assert_eq!(array(&parts(&n).unwrap()).len(), 1);
    }
}

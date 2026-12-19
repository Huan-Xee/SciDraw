//! Portable, editable paths. Importers normalize curves to explicit absolute
//! coordinate pairs in the node's original frame. No XML or CSS is retained.
use super::*;

pub(super) fn validate(n: &V) -> Result<()> {
    let p = &n["params"];
    keys(p, "d w h sw fill stroke")?;
    ensure(
        num(&p["w"], 0.05, 1000.)
            && num(&p["h"], 0.05, 1000.)
            && num(&p["sw"], 0., 20.)
            && p["fill"].is_boolean()
            && p["stroke"].is_boolean()
            && (p["fill"] == true || (p["stroke"] == true && real(&p["sw"]) > 0.)),
        "矢量图形尺寸或颜色设置无效",
    )?;
    let path = text(&p["d"]);
    ensure(
        !path.is_empty()
            && path.len() <= 256 * 1024
            && path.bytes().all(|b| b == b' ' || b.is_ascii_graphic()),
        "矢量路径为空或超过 256 KiB",
    )?;
    let mut tokens = path.split_ascii_whitespace();
    let mut first = true;
    let mut drawn = false;
    while let Some(cmd) = tokens.next() {
        ensure(!first || cmd == "M", "矢量路径应以 M 开头")?;
        first = false;
        let pairs = match cmd {
            "M" | "L" => 1,
            "Q" => 2,
            "C" => 3,
            "Z" => 0,
            _ => return Err(invalid("矢量路径指令无效")),
        };
        drawn |= matches!(cmd, "L" | "Q" | "C");
        for _ in 0..pairs {
            for bound in ["w", "h"] {
                let value = tokens.next().and_then(|s| s.parse::<f64>().ok());
                ensure(
                    value.is_some_and(|v| v >= 0. && v <= real(&p[bound]) + 1e-6),
                    "矢量路径坐标无效",
                )?;
            }
        }
    }
    ensure(drawn, "矢量路径没有可绘制的线段")
}

pub(super) fn parts(n: &V) -> Result<V> {
    validate(n)?;
    let [x, y, w, h] = frame(n);
    let p = &n["params"];
    let s = &n["overrides"];
    ensure(
        ["fill", "accent"]
            .iter()
            .all(|k| s.get(k).is_none_or(color)),
        "矢量路径颜色无效",
    )?;
    let d = paths::transform(text(&p["d"]), x, y, w / real(&p["w"]), h / real(&p["h"]))?;
    let fill = if p["fill"] == true {
        s["fill"].as_str().unwrap_or(PALE)
    } else {
        "none"
    };
    let stroke = if p["stroke"] == true {
        s["accent"].as_str().unwrap_or(INK)
    } else {
        "none"
    };
    let sw = if p["stroke"] == true {
        if let Some(pt) = s.get("strokePt") {
            ensure(stroke_pt(pt), "矢量线宽无效")?;
            real(pt) * PT
        } else {
            real(&p["sw"]) * s["printScale"].as_f64().unwrap_or(1.)
        }
    } else {
        0.
    };
    Ok(json!([{"id":n["id"],"kind":"path","d":d,"fill":fill,"stroke":stroke,"sw":sw}]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_canonical_paths_are_accepted_and_scaled() {
        let mut n = json!({"id":"v","frameMm":{"x":5,"y":10,"w":40,"h":10},
            "params":{"d":"M 0 0 L 20 0 Q 20 10 10 10 Z","w":20,"h":10,"sw":0.3,"stroke":true,"fill":false},
            "overrides":{"accent":"#789ABC"}});
        let p = parts(&n).unwrap();
        assert_eq!(p[0]["d"], "M 5 10 L 45 10 Q 45 20 25 20 Z");
        assert_eq!(p[0]["fill"], "none");
        assert_eq!(p[0]["stroke"], "#789ABC");
        n["overrides"]["accent"] = "url(https://example.org/image)".into();
        assert!(parts(&n).is_err());
        n["overrides"]["accent"] = "#789ABC".into();
        for bad in [
            "",
            "M 0 0 L\n2 3",
            "M 0 0 Z",
            "M 0 0 L 8",
            "M 0 0 L NaN 2",
            "M 0 0 L -1 5",
            "M 0 0 L 5 11",
            "M 0 0 L 5 5 <script>",
        ] {
            n["params"]["d"] = bad.into();
            assert!(parts(&n).is_err());
        }
    }
}

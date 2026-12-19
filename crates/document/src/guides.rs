//! Guides belong to the active artboard. They never become scene primitives.
use super::*;
use scidraw_geometry::round;

const MAX_GUIDES: usize = 128;
fn checked(doc: &Value, axis: &Value, at: &Value) -> Reply<f64> {
    let dimension = match axis.as_str() {
        Some("x") => "widthMm",
        Some("y") => "heightMm",
        _ => return Err(invalid("参考线方向无效")),
    };
    let bound = doc["boards"][0][dimension]
        .as_f64()
        .ok_or_else(|| invalid("画板尺寸无效"))?;
    at.as_f64()
        .filter(|mm| (0.0..=bound).contains(mm))
        .ok_or_else(|| invalid("参考线超出画板，请调整参考线位置或画板尺寸"))
}
pub(super) fn validate(doc: &Value) -> Reply<()> {
    let Some(lines) = doc.get("guides") else {
        return Ok(());
    };
    let lines = lines
        .as_array()
        .filter(|list| list.len() <= MAX_GUIDES)
        .ok_or_else(|| invalid("每个画板最多支持 128 条参考线"))?;
    let mut seen = HashSet::new();
    for line in lines {
        keys(line, "axis mm")?;
        let mm = checked(doc, &line["axis"], &line["mm"])?;
        if !seen.insert((text(&line["axis"]), round(mm).to_bits())) {
            return Err(invalid("此位置已有参考线"));
        }
    }
    Ok(())
}
pub(super) fn apply(doc: &mut Value, op: &Value) -> Reply<()> {
    let mut lines = array(&doc["guides"]).to_vec();
    let index = || {
        number(&op["index"])
            .and_then(|n| usize::try_from(n).ok())
            .filter(|i| *i < lines.len())
            .ok_or_else(|| invalid("参考线不存在"))
    };
    match text(&op["op"]) {
        "guide.add" => {
            keys(op, "op axis mm")?;
            let mm = checked(doc, &op["axis"], &op["mm"])?;
            lines.push(json!({"axis":op["axis"],"mm":round(mm)}));
        }
        "guide.move" => {
            keys(op, "op index mm")?;
            let i = index()?;
            let mm = checked(doc, &lines[i]["axis"], &op["mm"])?;
            lines[i]["mm"] = json!(round(mm));
        }
        "guide.delete" => {
            keys(op, "op index")?;
            let i = index()?;
            lines.remove(i);
        }
        "guide.clear" => {
            keys(op, "op")?;
            lines.clear();
        }
        _ => return Err(invalid("未知参考线操作")),
    }
    if lines.is_empty() {
        doc.as_object_mut().unwrap().remove("guides");
    } else {
        doc["guides"] = Value::Array(lines);
    }
    validate(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guides_obey_their_own_axis_and_preserve_v1_when_cleared() {
        let plain = json!({"boards":[{"widthMm":160,"heightMm":90}]});
        let mut doc = plain.clone();
        let add = |axis: &str, mm: f64| json!({"op":"guide.add","axis":axis,"mm":mm});
        for op in [
            add("y", 90.01),
            add("x", -0.01),
            add("z", 25.0),
            json!({"op":"guide.delete","index":0}),
        ] {
            assert!(apply(&mut doc, &op).is_err());
            assert_eq!(doc, plain);
        }
        apply(&mut doc, &add("x", 125.0)).unwrap();
        apply(&mut doc, &add("y", 90.0)).unwrap();
        let mut invalid = doc.clone();
        invalid["boards"][0]["widthMm"] = json!(124);
        assert!(validate(&invalid).is_err());
        assert!(apply(&mut doc.clone(), &add("x", 125.0)).is_err());
        apply(&mut doc, &json!({"op":"guide.move","index":0,"mm":90})).unwrap();
        assert_eq!(doc["guides"][0]["mm"].as_f64(), Some(90.0));
        apply(&mut doc, &json!({"op":"guide.delete","index":1})).unwrap();
        apply(&mut doc, &json!({"op":"guide.clear"})).unwrap();
        assert_eq!(doc, plain);
    }
    #[test]
    fn reject_too_many_guides_and_malformed_fields() {
        let mut doc = json!({"boards":[{"widthMm":160,"heightMm":90}]});
        doc["guides"] = (0..MAX_GUIDES)
            .map(|i| json!({"axis":"x","mm":i}))
            .collect();
        validate(&doc).unwrap();
        assert!(apply(&mut doc, &json!({"op":"guide.add","axis":"y","mm":12})).is_err());
        doc["guides"] = json!([{"axis":"x","mm":3,"id":"unknown"}]);
        assert!(validate(&doc).is_err());
    }
}

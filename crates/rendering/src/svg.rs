//! Static export and the much more restricted API-1 illustration import.
//! Imported markup and attributes never reach WebKit.
use crate::{
    ffi::*,
    geometry::{Part, Shape},
    Budget, Failure, Scene,
};
use quick_xml::{
    events::{BytesStart, Event},
    Reader,
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, ffi::c_void, fmt::Write};

pub fn num(n: f64) -> String {
    if n == 0. {
        return "0".into();
    }
    if n.abs() < 1e-4 {
        let mut s = format!("{n:e}");
        if let Some(i) = s.find("e-") {
            if s.len() - i == 3 {
                s.insert(i + 2, '0')
            }
        }
        s
    } else {
        n.to_string()
    }
}
impl Scene {
    pub fn svg(&self) -> crate::Result<Vec<u8>> {
        let w = num(self.width);
        let h = num(self.height);
        let mut xml = format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}" stroke-linejoin="round" stroke-linecap="butt">
<rect width="{w}" height="{h}" fill="#FFFFFF"/>
"##
        );
        let mut images = std::collections::HashSet::new();
        let mut index = 0;
        for node in self
            .parts
            .chunk_by(|a, b| a.id == b.id && a.opacity == b.opacity)
        {
            let opacity = node[0].opacity;
            if opacity < 1. {
                writeln!(xml, r#"<g opacity="{opacity}">"#).unwrap();
            }
            for parts in node.chunk_by(|a, b| a.shade == b.shade) {
                if let Some(alpha) = parts[0].shade {
                    writeln!(xml, r#"<g opacity="{alpha}">"#).unwrap();
                }
                for p in parts {
                    let i = index;
                    index += 1;
                    if let Some(m) = &p.matrix {
                        writeln!(
                            xml,
                            r#"<g transform="matrix({} {} {} {} {} {})">"#,
                            num(m.a),
                            num(m.b),
                            num(m.c),
                            num(m.d),
                            num(m.tx),
                            num(m.ty)
                        )
                        .unwrap();
                    }
                    let attrs = if let Some(g) = &p.gradient {
                        writeln!(xml,r#"<defs><linearGradient id="grad-{i}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs>"#,num(g.start.x),num(g.start.y),num(g.end.x),num(g.end.y),p.fill.name,g.color).unwrap();
                        format!(r#"id="part-{i}" fill="url(#grad-{i})""#)
                    } else {
                        format!(r#"id="part-{i}" fill="{}""#, p.fill.name)
                    };
                    match &p.shape {
                        Shape::Image(photo) => {
                            let key = &photo.asset.key;
                            let frame = photo.frame;
                            let [x, y, w, h] = photo.crop.map(num);
                            if images.insert(key) {
                                writeln!(xml,r#"<defs><image id="img-{key}" x="0" y="0" width="1" height="1" preserveAspectRatio="none" xmlns:xlink="http://www.w3.org/1999/xlink" xlink:href="data:image/png;base64,{}"/></defs>"#,photo.asset.data).unwrap();
                            }
                            writeln!(xml,r##"<svg {attrs} x="{}" y="{}" width="{}" height="{}" viewBox="{x} {y} {w} {h}" preserveAspectRatio="none" overflow="hidden"><use xmlns:xlink="http://www.w3.org/1999/xlink" xlink:href="#img-{key}"/></svg>"##,num(frame.origin.x),num(frame.origin.y),num(frame.w),num(frame.h)).unwrap();
                        }
                        Shape::Label(t) => {
                            let text = t
                                .value
                                .replace('&', "&amp;")
                                .replace('<', "&lt;")
                                .replace('>', "&gt;");
                            let style = if t.italic {
                                r#" font-style="italic""#
                            } else {
                                ""
                            };
                            writeln!(xml,r#"<text {attrs} x="{}" y="{}" text-anchor="{}" font-family="'Helvetica Neue','PingFang SC',sans-serif" font-size="{}" font-weight="{}"{style} xml:space="preserve">{text}</text>"#,num(t.x),num(t.y),t.anchor,num(t.size),t.weight).unwrap();
                        }
                        Shape::Path { svg, .. } => {
                            write!(xml, "<{svg} {attrs}").unwrap();
                            if p.sw > 0. {
                                write!(
                                    xml,
                                    r#" stroke="{}" stroke-width="{}""#,
                                    p.stroke.name,
                                    num(p.sw)
                                )
                                .unwrap();
                                if !p.dash.is_empty() {
                                    let d = p
                                        .dash
                                        .iter()
                                        .copied()
                                        .map(num)
                                        .collect::<Vec<_>>()
                                        .join(" ");
                                    write!(xml, r#" stroke-dasharray="{d}""#).unwrap();
                                }
                            }
                            xml.push_str("/>\n");
                        }
                    }
                    if p.matrix.is_some() {
                        xml.push_str("</g>\n");
                    }
                }
                if parts[0].shade.is_some() {
                    xml.push_str("</g>\n");
                }
            }
            if opacity < 1. {
                xml.push_str("</g>\n");
            }
        }
        xml.push_str("</svg>\n");
        let mut reader = Reader::from_str(&xml);
        loop {
            match reader.read_event() {
                Ok(Event::Eof) => break,
                Ok(_) => {}
                Err(_) => return Err(Failure::new("导出的 SVG 结构校验未通过", "EXPORT_INVALID")),
            }
        }
        Ok(xml.into_bytes())
    }
}

type Attributes = BTreeMap<String, String>;
fn attributes(tag: &BytesStart<'_>) -> Result<Attributes, String> {
    let mut attrs = Attributes::new();
    for attr in tag.attributes() {
        let a = attr.map_err(|_| "SVG 属性重复或语法无效。")?;
        if a.value.contains('<') {
            return Err("SVG 属性不能包含标记。".into());
        }
        attrs.insert(a.key.0.into(), a.value.into_owned());
    }
    Ok(attrs)
}
fn root(tag: &BytesStart<'_>, size: [f64; 2]) -> Result<(), String> {
    let attrs = attributes(tag)?;
    let view = attrs.get("viewBox").and_then(|v| {
        v.split_whitespace()
            .map(|s| s.parse::<f64>().ok())
            .collect::<Option<Vec<_>>>()
    });
    let matches_len = |k: &str, x: f64| {
        attrs
            .get(k)
            .is_none_or(|s| s.strip_suffix("mm").and_then(|v| v.parse::<f64>().ok()) == Some(x))
    };
    if tag.name().0 != "svg"
        || attrs
            .keys()
            .any(|k| !matches!(k.as_str(), "xmlns" | "viewBox" | "width" | "height"))
        || attrs.get("xmlns").map(String::as_str) != Some("http://www.w3.org/2000/svg")
        || view.as_deref() != Some(&[0., 0., size[0], size[1]])
        || !matches_len("width", size[0])
        || !matches_len("height", size[1])
    {
        return Err("需要与 sizeMm 相同的毫米宽高和原点为零的 viewBox。".into());
    }
    Ok(())
}
fn scalar(x: f64) -> Value {
    if x.fract() == 0. {
        Value::from(x as i64)
    } else {
        Value::from(x)
    }
}

fn shape(tag: &BytesStart<'_>, size: [f64; 2], budget: &mut Budget) -> Result<Value, String> {
    let kind = tag.name().0;
    let bad = || format!("{kind} 属性无效。只支持平面坐标、纯色与描边。");
    let attrs = attributes(tag)?;
    for k in attrs.keys() {
        if !matches!(k.as_str(), "stroke" | "stroke-width" | "fill")
            && !(kind == "rect" && matches!(k.as_str(), "x" | "y" | "width" | "height" | "rx"))
            && !(kind == "path" && k == "d")
        {
            return Err(bad());
        }
    }
    let number = |key: &str, default: &str| {
        attrs
            .get(key)
            .map(String::as_str)
            .unwrap_or(default)
            .parse::<f64>()
            .ok()
            .filter(|x| (0.0..=1000.0).contains(x))
            .ok_or_else(bad)
    };
    let stroke = attrs.get("stroke").map(String::as_str).unwrap_or("none");
    let fill = attrs.get("fill").map(String::as_str).unwrap_or("#000000");
    let sw = number("stroke-width", if stroke == "none" { "0" } else { "1" })?;
    if sw > 20. || (fill == "none" && (stroke == "none" || sw == 0.)) {
        return Err(bad());
    }
    let mut value = json!({"kind":kind,"fill":fill,"stroke":stroke,"sw":scalar(sw)});
    if kind == "rect" {
        for (field, key, default) in [
            ("x", "x", "0"),
            ("y", "y", "0"),
            ("w", "width", ""),
            ("h", "height", ""),
            ("r", "rx", "0"),
        ] {
            value[field] = scalar(number(key, default)?);
        }
    } else {
        let path = attrs
            .get("d")
            .filter(|d| d.len() <= 16384 && !d.contains(['C', 'Q']))
            .ok_or_else(bad)?;
        value["d"] = Value::String(path.clone());
    }
    let part = Part::parse(&value, budget).map_err(|e| e.describe())?;
    if part.bounds.overflow(size[0], size[1]) > 1e-7 {
        return Err(format!("{kind} 超出插图边界。"));
    }
    if let ("path", Shape::Path { raw, .. }) = (kind, &part.shape) {
        let mut out = String::new();
        // SAFETY: CGPathApply visits the live path synchronously. The parser
        // permits only move, line and close segments in an API-1 snapshot.
        unsafe { CGPathApply(raw.ptr(), (&mut out as *mut String).cast(), segment) };
        if out.len() > 16384 {
            return Err(bad());
        }
        value["d"] = out.into();
    }
    Ok(value)
}
unsafe extern "C" fn segment(state: *mut c_void, element: *const PathElement) {
    let out = &mut *state.cast::<String>();
    let el = &*element;
    if !out.is_empty() {
        out.push(' ')
    }
    if el.kind == 4 {
        out.push('Z');
        return;
    }
    let point = *el.points;
    out.push(if el.kind == 0 { 'M' } else { 'L' });
    out.push_str(&num(point.x));
    out.push(' ');
    out.push_str(&num(point.y));
}

fn read_svg(reader: &mut Reader<&[u8]>, size: [f64; 2]) -> Result<Value, String> {
    let mut parts = vec![];
    let mut seen = false;
    let mut depth = 0_usize;
    let mut budget = Budget::default();
    let invalid = || "SVG 语法有误或缺少图元。".to_string();
    reader.config_mut().expand_empty_elements = true;
    loop {
        match reader.read_event().map_err(|_| invalid())? {
            Event::Start(tag) => {
                if depth == 0 {
                    if seen {
                        return Err(invalid());
                    }
                    root(&tag, size)?;
                    seen = true;
                } else {
                    if depth != 1 || parts.len() >= 2000 || !matches!(tag.name().0, "rect" | "path")
                    {
                        return Err(format!(
                            "不接受 {} 元素或图元过多，请使用至多 2000 个矩形或折线路径。",
                            tag.name().0
                        ));
                    }
                    parts.push(shape(&tag, size, &mut budget)?);
                }
                depth += 1;
            }
            Event::End(_) => depth = depth.checked_sub(1).ok_or_else(invalid)?,
            Event::Text(t) if t.chars().all(char::is_whitespace) => {}
            Event::Text(_) => return Err("请将文字改为宿主中的独立标注。".into()),
            Event::Eof if depth == 0 && !parts.is_empty() => return Ok(Value::Array(parts)),
            _ => return Err(invalid()),
        }
    }
}
/// Accept only the version-1 declarative illustration subset. No external
/// references, entities, CSS, scripts, nested tags or text are interpreted.
pub fn parse_svg(xml: &[u8], size: [f64; 2], name: &str) -> Result<Value, String> {
    let bad = || format!("{name} 仅接受纯 UTF-8 SVG，禁止声明、实体或外部引用。");
    if xml.len() > 1_048_576 || xml.contains(&0) {
        return Err(bad());
    }
    let src = std::str::from_utf8(xml).map_err(|_| bad())?;
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    if src.contains("<!")
        || src.contains("<?")
        || src.contains('&')
        || src.chars().any(|c| {
            matches!(c, '\u{fffe}' | '\u{ffff}') || (c < ' ' && !matches!(c, '\t' | '\n' | '\r'))
        })
        || size.iter().any(|n| !n.is_finite() || *n <= 0.)
    {
        return Err(bad());
    }
    let mut reader = Reader::from_str(src);
    read_svg(&mut reader, size).map_err(|e| {
        let line = 1 + src
            .bytes()
            .take(reader.buffer_position() as usize)
            .filter(|&b| b == b'\n')
            .count();
        format!("{name} 第 {line} 行，{e}")
    })
}

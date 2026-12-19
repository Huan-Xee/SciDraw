use super::*;
use crate::path::{numbers, Affine, Path, Point};
use crate::xml::Element;
use std::collections::{BTreeMap, HashMap};

fn length(text: &str, base: f64, scale: f64) -> Res<f64> {
    let text = text.trim();
    if let Some(n) = text.strip_suffix('%') {
        return Ok(value(n, 0.)? * base / 100.);
    }
    for (unit, mm) in [
        ("mm", 1.),
        ("cm", 10.),
        ("pt", g::PT),
        ("pc", 12. * g::PT),
        ("in", 25.4),
        ("Q", 0.25),
    ] {
        if let Some(raw) = text.strip_suffix(unit) {
            return Ok(value(raw, 0.)? * mm / scale);
        }
    }
    value(text.strip_suffix("px").unwrap_or(text), 0.)
}
type Style = BTreeMap<String, String>;
fn attr<'a>(s: &'a Style, k: &str, default: &'a str) -> &'a str {
    s.get(k).map_or(default, String::as_str)
}
fn declarations(raw: &str, s: &mut Style) {
    for field in raw.split(';') {
        if let Some((k, v)) = field.split_once(':') {
            if v.trim() != "inherit" {
                s.insert(k.trim().to_lowercase(), v.trim().to_owned());
            }
        }
    }
}
fn collect<'a>(
    e: &'a Element,
    ids: &mut HashMap<&'a str, &'a Element>,
    css: &mut HashMap<String, Style>,
    budget: &mut usize,
    warnings: &mut Warnings,
) -> Res<()> {
    let key = e.attr("id");
    if !key.is_empty() && ids.insert(key, e).is_some() {
        return Err("SVG 元素 ID 重复".into());
    }
    if e.tag == "style" {
        let text = &e.text;
        let lower = text.to_ascii_lowercase();
        if text.len() > 64 * 1024
            || lower.contains("@import")
            || lower
                .split("url(")
                .skip(1)
                .any(|s| !s.trim_start_matches([' ', '\'', '"']).starts_with('#'))
        {
            return Err("SVG 样式表过长或引用外部内容".into());
        }
        for rule in text.split('}') {
            let Some((selectors, style)) = rule.split_once('{') else {
                continue;
            };
            let mut props = Style::new();
            declarations(style, &mut props);
            if selectors.matches(',').count() > 64 || props.len() > 100 {
                return Err("SVG 样式规则过多".into());
            }
            for key in selectors.split(',').map(str::trim) {
                *budget = budget
                    .checked_sub(key.len() + style.len() + 64)
                    .ok_or("SVG 样式规则过多")?;
                if key
                    .chars()
                    .all(|c| c.is_alphanumeric() || ".#_-".contains(c))
                {
                    css.entry(key.into()).or_default().extend(props.clone());
                } else {
                    warnings.insert("仅转换 SVG 元素、类及 ID 的简单样式规则");
                }
            }
        }
    }
    for ch in &e.children {
        collect(ch, ids, css, budget, warnings)?;
    }
    Ok(())
}
fn pigment(s: &Style, k: &str, default: &str, warnings: &mut Warnings) -> Option<String> {
    let mut raw = attr(s, k, default);
    if raw.eq_ignore_ascii_case("currentColor") {
        raw = attr(s, "color", "black")
    }
    if raw == "none" || raw == "transparent" || attr(s, &format!("{k}-opacity"), "1") == "0" {
        return None;
    }
    color(raw).or_else(|| {
        warnings.insert("部分颜色、渐变或纹理无法直接转换，已使用纯色");
        Some(g::INK.into())
    })
}
struct Converter<'a> {
    page: Page,
    size: Point,
    ids: HashMap<&'a str, &'a Element>,
    css: HashMap<String, Style>,
    work: usize,
    remaining: usize,
    warnings: &'a mut Warnings,
}
impl Converter<'_> {
    fn visit(
        &mut self,
        e: &Element,
        parent: Affine,
        base: &Style,
        depth: u8,
    ) -> Res<Option<String>> {
        if depth > 48 || self.work > 50000 {
            return Err("SVG 引用循环或嵌套过深".into());
        }
        self.work += 1;
        let tag = e.tag.as_str();
        if matches!(
            tag,
            "title"
                | "desc"
                | "defs"
                | "metadata"
                | "style"
                | "clipPath"
                | "mask"
                | "marker"
                | "linearGradient"
                | "radialGradient"
                | "pattern"
                | "filter"
        ) {
            return Ok(None);
        }
        self.remaining = self
            .remaining
            .checked_sub(e.attrs.values().map(String::len).sum::<usize>() + e.text.len())
            .ok_or("SVG 内部引用展开后过大")?;
        if e.attr("style").len() > 64 * 1024 {
            return Err("SVG 样式过于复杂".into());
        }
        let mut style = base.clone();
        for (k, v) in &e.attrs {
            if matches!(
                k.as_str(),
                "fill"
                    | "stroke"
                    | "stroke-width"
                    | "font-size"
                    | "font-weight"
                    | "font-style"
                    | "font-family"
                    | "text-anchor"
                    | "visibility"
                    | "display"
                    | "color"
                    | "opacity"
                    | "fill-opacity"
                    | "stroke-opacity"
                    | "fill-rule"
                    | "stroke-dasharray"
                    | "clip-path"
                    | "mask"
                    | "filter"
                    | "marker-end"
                    | "marker-start"
            ) && v != "inherit"
            {
                style.insert(k.clone(), v.clone());
            }
        }
        if !self.css.is_empty() {
            if let Some(rule) = self.css.get(tag) {
                style.extend(rule.clone())
            }
            for class in e.attr("class").split_whitespace().take(64) {
                if let Some(rule) = self.css.get(&format!(".{class}")) {
                    style.extend(rule.clone())
                }
            }
            if let Some(rule) = self.css.get(&format!("#{}", e.attr("id"))) {
                style.extend(rule.clone())
            }
        }
        declarations(e.attr("style"), &mut style);
        if style.len() > 128
            || style.iter().any(|(k, v)| k.len() > 128 || v.len() > 4096)
            || style.values().map(String::len).sum::<usize>() > 16 * 1024
        {
            return Err("SVG 样式过于复杂".into());
        }
        if attr(&style, "display", "") == "none"
            || attr(&style, "visibility", "") == "hidden"
            || attr(&style, "opacity", "1") == "0"
        {
            return Ok(None);
        }
        if ["opacity", "fill-opacity", "stroke-opacity"]
            .iter()
            .any(|k| {
                style
                    .get(*k)
                    .is_some_and(|v| !matches!(v.as_str(), "0" | "1" | "1.0"))
            })
        {
            self.warnings.insert("半透明颜色按不透明纯色导入");
        }
        if [
            "filter",
            "mask",
            "clip-path",
            "stroke-dasharray",
            "marker-end",
            "marker-start",
        ]
        .iter()
        .any(|k| style.get(*k).is_some_and(|v| v != "none"))
            || attr(&style, "fill-rule", "") == "evenodd"
        {
            self.warnings
                .insert("未保留滤镜、裁剪、虚线、奇偶填充或线端标记等高级外观");
        }
        let t = parent.mul(Affine::parse(e.attr("transform"))?);
        let scale = t.scale();
        if !scale.is_finite() || !(1e-10..1e7).contains(&scale) {
            return Err("SVG 使用了无效缩放比例".into());
        }
        let dim = |k: &str, i: usize| length(e.attr(k), self.size[i], scale);
        let xy = || -> Res<Point> { Ok([dim("x", 0)?, dim("y", 1)?]) };
        if matches!(tag, "g" | "svg" | "symbol" | "a" | "switch") {
            let mut members = vec![];
            if tag == "svg" && depth > 0 {
                return Err("嵌套 SVG 需先展开为普通图层".into());
            }
            for child in &e.children {
                if child.tag == "symbol" {
                    continue;
                }
                if let Some(id) = self.visit(child, t, &style, depth + 1)? {
                    members.push(id);
                    if tag == "switch" {
                        break;
                    }
                }
            }
            if tag == "svg" {
                return Ok(None);
            }
            return Ok(self.page.group(members));
        }
        if tag == "use" {
            let key = e
                .attr("href")
                .strip_prefix('#')
                .or_else(|| e.attr("xlink:href").strip_prefix('#'))
                .ok_or("SVG 缺少内部引用")?;
            let target = *self.ids.get(key).ok_or("SVG 引用了不存在的图形")?;
            if target.tag == "symbol" && target.attrs.contains_key("viewBox") {
                self.warnings
                    .insert("符号按自身坐标导入，未套用单独的 viewBox");
            }
            let [x, y] = xy()?;
            return self.visit(target, t.mul(Affine::translate(x, y)), &style, depth + 1);
        }
        let fill = pigment(&style, "fill", "black", self.warnings);
        let stroke = pigment(&style, "stroke", "none", self.warnings);
        if fill.is_none() && stroke.is_none() {
            return Ok(None);
        }
        if tag == "text" {
            let raw = if e.attr("xml:space") == "preserve" {
                e.text.replace(['\r', '\n', '\t'], " ")
            } else {
                label(&e.text)
            };
            if raw.trim().is_empty() {
                return Ok(None);
            }
            if !e.children.is_empty() || t.1 != 0. || t.2 != 0. || style.contains_key("font-style")
            {
                self.warnings
                    .insert("文字使用本机字体，分段、斜体或旋转文字合并为普通可编辑文本");
            }
            let size = length(attr(&style, "font-size", "16"), 16., scale)? * scale / g::PT;
            let font = size.clamp(3., 96.);
            if font != size {
                self.warnings.insert("字号已调整至 3 到 96 pt 范围");
            }
            let weight = match attr(&style, "font-weight", "400") {
                "500" => 500,
                "600" => 600,
                "bold" | "700" | "800" | "900" => 700,
                _ => 400,
            };
            let coord = |k: &str, i: usize| -> Res<f64> {
                if e.attr(k).is_empty() {
                    if let Some(span) = e.child("tspan") {
                        return length(span.attr(k), self.size[i], scale);
                    }
                }
                dim(k, i)
            };
            let [x, y] = t.map([
                coord("x", 0)? + coord("dx", 0)?,
                coord("y", 1)? + coord("dy", 1)?,
            ]);
            let w = (raw
                .chars()
                .map(|c| if c.is_ascii() { 0.56 } else { 1. })
                .sum::<f64>()
                * font
                * g::PT)
                .max(0.1);
            let h = font * g::PT * 1.3;
            let x = x - w * match attr(&style, "text-anchor", "start") {
                "end" => 1.,
                "middle" => 0.5,
                _ => 0.,
            };
            let y = y - h / 2. - font * g::PT * 0.35;
            let id=self.page.node("core.text",&raw,[x,y,w,h],json!({"text":raw}),json!({"size":g::round(font),"weight":weight,"ink":fill.or(stroke).unwrap_or_else(||g::INK.into())}))?;
            return Ok(Some(id));
        }
        let sw = if stroke.is_some() {
            length(attr(&style, "stroke-width", "1"), 1., scale)? * scale
        } else {
            0.
        };
        if !(0.0..=20.).contains(&sw) {
            return Err("SVG 描边宽度应在 0 到 20 mm 之间".into());
        }
        let stroke = stroke.filter(|_| sw > 0.);
        if stroke.is_none() && (fill.is_none() || tag == "line") {
            return Ok(None);
        }
        let name = match e.attr("id") {
            "" => tag,
            v => v,
        };
        let p = match tag {
            "path" => Path::parse(e.attr("d"))?,
            "line" => Path::polygon(
                &[
                    [dim("x1", 0)?, dim("y1", 1)?],
                    [dim("x2", 0)?, dim("y2", 1)?],
                ],
                false,
            ),
            "polygon" | "polyline" => {
                let pts = numbers(e.attr("points"), 65536)?;
                if pts.len() < 4 || !pts.len().is_multiple_of(2) {
                    return Err("SVG 折线缺少坐标".into());
                }
                Path::polygon(pts.as_chunks::<2>().0, tag == "polygon")
            }
            "rect" | "ellipse" | "circle" => {
                let ellipse = tag != "rect";
                let [x, y, w, h] = if !ellipse {
                    let [x, y] = xy()?;
                    [x, y, dim("width", 0)?, dim("height", 1)?]
                } else {
                    let (rx, ry) = if tag == "circle" {
                        let r = dim("r", 0)?;
                        (r, r)
                    } else {
                        (dim("rx", 0)?, dim("ry", 1)?)
                    };
                    [dim("cx", 0)? - rx, dim("cy", 1)? - ry, rx * 2., ry * 2.]
                };
                if w <= 0. || h <= 0. {
                    self.warnings.insert("已略过尺寸为零或负值的图形");
                    return Ok(None);
                }
                let rx = if ellipse {
                    w / 2.
                } else if e.attr("rx").is_empty() {
                    dim("ry", 1)?
                } else {
                    dim("rx", 0)?
                };
                let ry = if ellipse {
                    h / 2.
                } else if e.attr("ry").is_empty() {
                    rx
                } else {
                    dim("ry", 1)?
                };
                let [tx, ty] = t.map([x, y]);
                let [bw, bh] = [t.0 * w, t.3 * h];
                if !ellipse
                    && self.page.nodes.is_empty()
                    && fill.as_deref() == Some("#FFFFFF")
                    && stroke.is_none()
                    && tx == 0.
                    && ty == 0.
                    && (bw - self.page.w).abs() < 0.001
                    && (bh - self.page.h).abs() < 0.001
                    && e.attr("id").is_empty()
                    && t.1 == 0.
                    && t.2 == 0.
                {
                    self.warnings.insert("纯白背景由画板本身提供");
                    return Ok(None);
                }
                if t.1 == 0.
                    && t.2 == 0.
                    && bw > 0.
                    && bh > 0.
                    && (ellipse || rx == 0. || ry == 0.)
                    && fill.is_some()
                    && stroke.is_some()
                    && (sw - 0.32).abs() < 0.0001
                {
                    let ty = if ellipse {
                        "core.ellipse"
                    } else {
                        "core.shape"
                    };
                    return self
                        .page
                        .node(
                            ty,
                            name,
                            [tx, t.5 + t.3 * y, bw, bh],
                            json!({}),
                            json!({"accent":stroke,"fill":fill}),
                        )
                        .map(Some);
                }
                if rx > 0. && ry > 0. {
                    Path::rounded([x, y, w, h], rx, ry)
                } else {
                    Path::polygon(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]], true)
                }
            }
            "image" => return Err("SVG 中包含位图，请先转换为可编辑矢量路径".into()),
            _ => {
                self.warnings
                    .insert("已略过不支持的 SVG 元素，请对照原图检查");
                return Ok(None);
            }
        };
        p.draw(
            &mut self.page,
            t,
            name,
            fill.as_deref(),
            stroke.as_deref(),
            sw,
        )
        .map(Some)
    }
}

pub fn read(root: &Element, warnings: &mut Warnings) -> Res<V> {
    let view = numbers(root.attr("viewBox"), 4)?;
    let (x, y, vw, vh) = match *view.as_slice() {
        [] => (0., 0., 0., 0.),
        [x, y, w, h] if w > 0. && h > 0. => (x, y, w, h),
        _ => return Err("SVG viewBox 无效".into()),
    };
    let dimension = |key: &str, view: f64, default: f64| -> Res<f64> {
        let base = (if view > 0. { view } else { default }) * PX;
        let attr = root.attr(key);
        if attr.is_empty() {
            Ok(base)
        } else {
            Ok(length(attr, base / PX, PX)? * PX)
        }
    };
    let w = dimension("width", vw, 300.)?;
    let h = dimension("height", vh, 150.)?;
    let [vw, vh] = if vw > 0. { [vw, vh] } else { [w / PX, h / PX] };
    let mut sx = w / vw;
    let mut sy = h / vh;
    let align = root.attr("preserveAspectRatio");
    if !align.starts_with("none") {
        sx = if align.contains("slice") {
            sx.max(sy)
        } else {
            sx.min(sy)
        };
        sy = sx;
    }
    let offset = |k: &str, space: f64| {
        if align.contains(&format!("{k}Min")) {
            0.
        } else if align.contains(&format!("{k}Max")) {
            space
        } else {
            space * 0.5
        }
    };
    let t = Affine(
        sx,
        0.,
        0.,
        sy,
        offset("x", w - sx * vw) - x * sx,
        offset("Y", h - sy * vh) - y * sy,
    );
    let name = root.child("title").map_or("SVG 图稿", |e| e.text.as_str());
    let page = Page::new(name, w, h)?;
    let mut ids = HashMap::new();
    let mut css = HashMap::new();
    let mut budget = 512 * 1024;
    collect(root, &mut ids, &mut css, &mut budget, warnings)?;
    let mut converter = Converter {
        page,
        ids,
        css,
        size: [vw, vh],
        work: 0,
        remaining: LIMIT * 2,
        warnings,
    };
    converter.visit(root, t, &Style::new(), 0)?;
    converter.page.finish(converter.warnings)
}

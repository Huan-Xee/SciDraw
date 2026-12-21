mod design;
use super::*;
use crate::path::{Affine, Path, Point};
use crate::xml::Element;
use base64::prelude::*;
use flate2::bufread::DeflateDecoder;
use percent_encoding::{percent_decode_str, utf8_percent_encode, NON_ALPHANUMERIC};
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
    io::Read,
};

fn diagram(text: &str, remaining: &mut usize) -> Res<Element> {
    let text = text.trim();
    if text.starts_with('<') {
        return xml::parse(text.as_bytes());
    }
    let bytes: Vec<_> = text.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    let packed = BASE64_STANDARD
        .decode(&bytes)
        .or_else(|_| BASE64_STANDARD_NO_PAD.decode(&bytes))
        .map_err(|_| "draw.io 画板编码无效")?;
    let mut data = String::new();
    let mut reader = DeflateDecoder::new(packed.as_slice());
    (&mut reader)
        .take(*remaining as u64 + 1)
        .read_to_string(&mut data)
        .map_err(|_| "draw.io 压缩内容无效")?;
    *remaining = remaining
        .checked_sub(data.len())
        .ok_or("画板解压后超过 8 MiB")?;
    if reader.total_in() as usize != packed.len() {
        return Err("draw.io 压缩流包含多余数据".into());
    }
    let raw = percent_decode_str(&data)
        .decode_utf8()
        .map_err(|_| "draw.io 字符编码无效")?;
    xml::parse(raw.as_bytes())
}
pub fn read(root: &Element, warnings: &mut Warnings) -> Res<Vec<V>> {
    let pages: Vec<_> = if root.tag == "mxfile" {
        root.children
            .iter()
            .filter(|v| v.tag == "diagram")
            .collect()
    } else {
        vec![root]
    };
    if pages.is_empty() || pages.len() > 128 {
        return Err("draw.io 文件应包含 1 到 128 张画板".into());
    }
    let mut remaining = LIMIT;
    let mut result = Vec::new();
    let mut total = 0;
    for (i, entry) in pages.iter().enumerate() {
        let expanded;
        let model = if entry.tag == "mxGraphModel" {
            *entry
        } else if let Some(model) = entry.child("mxGraphModel") {
            model
        } else {
            expanded = diagram(&entry.text, &mut remaining)?;
            &expanded
        };
        if model.tag != "mxGraphModel" {
            return Err("画板缺少 mxGraphModel".into());
        }
        let name = match entry.attr("name") {
            "" => format!("画板 {:02}", i + 1),
            name => name.into(),
        };
        let page = convert(model, &name, warnings)?;
        total += serde_json::to_vec(&page).map_err(|_| "画板转换失败")?.len();
        if total > LIMIT {
            return Err("转换后的内容超过 8 MiB".into());
        }
        result.push(page);
    }
    Ok(result)
}

struct Cell<'a> {
    source: &'a Element,
    id: &'a str,
    text: String,
    style: HashMap<&'a str, &'a str>,
}
impl<'a> Cell<'a> {
    fn parse(e: &'a Element) -> Res<Self> {
        let (source, id, raw) = if e.tag == "mxCell" {
            (e, e.attr("id"), e.attr("value"))
        } else {
            let c = e.child("mxCell").ok_or("未识别的 draw.io 图形")?;
            let title = match e.attr("label") {
                "" => c.attr("value"),
                s => s,
            };
            (
                c,
                if e.attr("id").is_empty() {
                    c.attr("id")
                } else {
                    e.attr("id")
                },
                title,
            )
        };
        if id.is_empty() || id.len() > 512 {
            return Err("draw.io 对象 ID 无效".into());
        }
        let style: HashMap<_, _> = source
            .attr("style")
            .split(';')
            .filter(|v| !v.is_empty())
            .map(|v| v.split_once('=').unwrap_or((v, "1")))
            .collect();
        if style.len() > 256 {
            return Err("对象样式过多".into());
        }
        let text = if style.get("html") == Some(&"1") {
            let mut content = String::new();
            let mut in_tag = false;
            for c in raw.chars() {
                match c {
                    '<' => in_tag = true,
                    '>' if in_tag => {
                        in_tag = false;
                        content.push(' ')
                    }
                    _ if !in_tag => content.push(c),
                    _ => {}
                }
            }
            let plain = content.replace("&nbsp;", " ");
            label(
                &quick_xml::escape::unescape(&plain).unwrap_or(std::borrow::Cow::Borrowed(&plain)),
            )
        } else {
            label(raw)
        };
        Ok(Self {
            source,
            id,
            text,
            style,
        })
    }
    fn group(&self) -> bool {
        self.style.contains_key("group") || self.field("shape") == "group"
    }
    fn field(&self, k: &str) -> &str {
        self.style.get(k).copied().unwrap_or("")
    }
    fn geo(&self) -> Option<&Element> {
        self.source.child("mxGeometry")
    }
    fn num(&self, name: &str) -> Res<f64> {
        self.geo().map_or(Ok(0.), |g| value(g.attr(name), 0.))
    }
    fn stroke_pt(&self, warnings: &mut Warnings) -> Res<Option<f64>> {
        let raw = self.field("strokeWidth");
        if matches!(raw, "" | "default") || self.field("strokeColor") == "none" {
            return Ok(None);
        }
        let pt = value(raw, 1.)? * 0.75;
        if !(0.01..=60.).contains(&pt) {
            warnings.insert("部分线宽超出支持范围，已限制在 0.01 到 60 pt");
        }
        Ok(Some(pt.clamp(0.01, 60.)))
    }
    fn rgb(&self, k: &str, default: &str, warnings: &mut Warnings) -> String {
        let raw = self.field(k);
        if raw.is_empty() || raw == "default" {
            return default.into();
        }
        if let Some(c) = color(raw) {
            return c;
        }
        warnings.insert("draw.io 中的透明或特殊颜色已替换为默认纯色");
        default.into()
    }
}
type Index<'a> = HashMap<&'a str, usize>;
fn origin(cell: &Cell, cells: &[Cell], indices: &Index, depth: u8) -> Res<Point> {
    if depth > 48 {
        return Err("draw.io 编组层级过深或含循环引用".into());
    }
    let (mut x, mut y) = (cell.num("x")?, cell.num("y")?);
    if let Some(idx) = indices.get(cell.source.attr("parent")) {
        let parent = &cells[*idx];
        if parent.geo().is_some() {
            let [px, py] = origin(parent, cells, indices, depth + 1)?;
            if let Some(geo) = cell.geo().filter(|g| g.attr("relative") == "1") {
                x *= parent.num("width")?;
                y *= parent.num("height")?;
                if let Some(offset) = geo.child("mxPoint") {
                    x += value(offset.attr("x"), 0.)?;
                    y += value(offset.attr("y"), 0.)?;
                }
            }
            x += px;
            y += py;
        }
    }
    Ok([x, y])
}
fn add_vertex(
    page: &mut Page,
    c: &Cell,
    frame: [f64; 4],
    degree: usize,
    warnings: &mut Warnings,
) -> Res<String> {
    let shape = c.field("shape");
    let numeric = value(c.field("fontSize"), 12.)? * 0.75;
    let font = g::round(numeric.clamp(3., 96.));
    let bold = c.field("fontStyle").parse::<u32>().unwrap_or(0) & 1 == 1;
    // draw.io has a bold bit. Retain intermediate SciDraw weights when this
    // optional hint agrees with the current value of that bit.
    let weight = match (bold, c.field("scidrawWeight")) {
        (false, "500") => 500,
        (true, "600") => 600,
        (true, _) => 700,
        (false, _) => 400,
    };
    let ink = c.rgb("fontColor", "#000000", warnings);
    let title = &c.text;
    if title.encode_utf16().count() > 160 {
        return Err("draw.io 单个标签超过 160 个字符，请先拆分文本".into());
    }
    if c.field("dashed") == "1" {
        warnings.insert("部分外观效果已简化");
    }
    if c.style.contains_key("text")
        || shape == "text"
        || (c.field("fillColor") == "none" && c.field("strokeColor") == "none")
    {
        return page.node(
            "core.text",
            title,
            frame,
            json!({"text":title}),
            json!({"ink":ink,"size":font,"weight":weight}),
        );
    }
    let accent = c.rgb("strokeColor", "#000000", warnings);
    let fill = c.rgb("fillColor", "#FFFFFF", warnings);
    let mut style = json!({"accent":accent,"fill":fill,"ink":ink,"size":font,"weight":weight});
    if let Some(pt) = c.stroke_pt(warnings)? {
        style["strokePt"] = pt.into();
    }
    if let Some(data) = c.style.get("scidrawVector") {
        if data.len() > 1024 * 1024 {
            return Err("draw.io 路径过长".into());
        }
        let json = percent_decode_str(data)
            .decode_utf8()
            .map_err(|_| "路径编码错误")?;
        let params: V = serde_json::from_str(&json).map_err(|_| "路径数据错误")?;
        g::validate_params(&json!({"type":"core.vector","params":params}), None).map_err(error)?;
        if params["stroke"] != true {
            style.as_object_mut().unwrap().remove("strokePt");
        }
        return page.node("core.vector", "矢量路径", frame, params, style);
    }
    if !c.field("image").is_empty() || shape == "image" {
        return Err("draw.io 图中含嵌入图片，请先转换为基本图形".into());
    }
    let alias = match shape {
        "ellipse" => "circle",
        "rhombus" => "diamond",
        "rounded" => "round-rect",
        "mxgraph.flowchart.terminator" => "pill",
        "mxgraph.flowchart.decision" => "diamond",
        "mxgraph.flowchart.database" | "cylinder3" => "cylinder",
        "" => [
            "ellipse",
            "rhombus",
            "triangle",
            "hexagon",
            "cylinder",
            "cloud",
            "parallelogram",
            "document",
            "trapezoid",
            "process",
            "swimlane",
        ]
        .iter()
        .find(|k| c.style.contains_key(**k))
        .map_or("", |&k| match k {
            "ellipse" => "circle",
            "rhombus" => "diamond",
            "process" => "subprocess",
            v => v,
        }),
        other => other,
    };
    if matches!(
        c.field("scidrawShape"),
        "circle" | "square" | "rounded-square" | "round-rect"
    ) && degree <= 1
        && (alias.is_empty() || alias == "circle")
    {
        return page.node(
            &format!("core.lib-{}", c.field("scidrawShape")),
            title,
            frame,
            json!({"title":title}),
            style,
        );
    }
    if c.field("scidrawShape") == "rect" && title.is_empty() && alias.is_empty() {
        return page.node("core.shape", "矩形", frame, json!({}), style);
    }
    if title.is_empty() && alias == "circle" {
        return page.node("core.ellipse", "椭圆", frame, json!({}), style);
    }
    if c.field("scidrawBlock") == "1" && title.encode_utf16().count() <= 80 && !title.is_empty() {
        let mut params = json!({"title":title});
        for (name, field) in [("scidrawInputs", "inputs"), ("scidrawOutputs", "outputs")] {
            if !c.field(name).is_empty() {
                let data = percent_decode_str(c.field(name))
                    .decode_utf8()
                    .map_err(|_| "端口编码错误")?;
                params[field] = serde_json::from_str(&data).map_err(|_| "端口数据错误")?;
            }
        }
        return page.node("core.block", title, frame, params, style);
    }
    let alias = if alias.is_empty() && c.field("rounded") == "1" {
        "round-rect"
    } else {
        alias
    };
    let library = format!("core.lib-{alias}");
    if degree <= 1 && !alias.is_empty() && g::get(&library).is_some() {
        return page.node(&library, title, frame, json!({"title":title}), style);
    }
    if !matches!(alias, "" | "rect" | "rectangle" | "label") {
        warnings.insert("部分特殊图形或多输入节点已转换为可编辑矩形模块");
    }
    if title.is_empty() {
        page.node("core.shape", "矩形", frame, json!({}), style)
    } else if title.encode_utf16().count() <= 80 {
        let mut params = json!({"title":title});
        if (2..=8).contains(&degree) {
            params["inputs"] = (1..=degree).map(|i| json!(format!("in{i}"))).collect();
        }
        page.node("core.block", title, frame, params, style)
    } else {
        let key = page.node("core.shape", "矩形", frame, json!({}), style.clone())?;
        let text = page.node(
            "core.text",
            title,
            frame,
            json!({"text":title}),
            json!({"ink":ink,"size":font,"weight":weight}),
        )?;
        warnings.insert("超长标签已拆分为独立可编辑文字");
        page.group(vec![key, text]).ok_or("无法组合标签".into())
    }
}
fn add_group(
    key: &str,
    groups: &HashMap<&str, Vec<&str>>,
    nodes: &HashMap<&str, String>,
    page: &mut Page,
    depth: u8,
) -> Res<Option<String>> {
    if depth > 48 {
        return Err("draw.io 编组嵌套过深".into());
    }
    if let Some(id) = nodes.get(key) {
        return Ok(Some(id.clone()));
    }
    let mut members = vec![];
    if let Some(children) = groups.get(key) {
        for child in children {
            if let Some(member) = add_group(child, groups, nodes, page, depth + 1)? {
                members.push(member)
            }
        }
    }
    Ok(page.group(members))
}
fn convert(model: &Element, name: &str, warnings: &mut Warnings) -> Res<V> {
    let root = model.child("root").ok_or("draw.io 页面缺少 root")?;
    let w = value(model.attr("pageWidth"), 0.)? * PX;
    let h = value(model.attr("pageHeight"), 0.)? * PX;
    let mut page = Page::new(name, w, h)?;
    let mut cells = vec![];
    let mut index = Index::new();
    let mut degree = HashMap::new();
    for e in &root.children {
        let c = Cell::parse(e)?;
        if c.field("html") == "1" && c.source.attr("value").contains('<') {
            warnings.insert("draw.io 富文本已转为单行可编辑文字");
        }
        if c.source.attr("visible") == "0" || c.field("locked") == "1" {
            warnings.insert("隐藏或锁定项已按可见、可编辑对象导入");
        }
        if index.insert(c.id, cells.len()).is_some() {
            return Err("draw.io 图形 ID 重复".into());
        }
        if c.source.attr("edge") == "1" {
            *degree.entry(c.source.attr("target")).or_insert(0) += 1;
        }
        cells.push(c);
    }
    let mut nodes = Index::new();
    let mut members = HashMap::new();
    let mut groups: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut roots = Vec::new();
    for c in &cells {
        if c.source.attr("vertex") != "1" {
            continue;
        }
        let parent = c.source.attr("parent");
        let [x, y] = origin(c, &cells, &index, 0)?;
        if index.get(parent).is_some_and(|p| cells[*p].group()) {
            groups.entry(parent).or_default().push(c.id)
        } else if c.group() {
            roots.push(c.id)
        }
        if c.group() {
            continue;
        }
        let (mut width, mut height) = (c.num("width")?, c.num("height")?);
        if width == 0. && !c.text.is_empty() {
            width = 80.
        }
        if height == 0. && !c.text.is_empty() {
            height = 20.
        }
        if width <= 0. || height <= 0. {
            return Err("draw.io 图形缺少有效宽高".into());
        }
        let frame = [x, y, width, height].map(|x| x * PX);
        let start = page.nodes.len();
        nodes.insert(c.id, start);
        let member = add_vertex(
            &mut page,
            c,
            frame,
            *degree.get(c.id).unwrap_or(&0),
            warnings,
        )?;
        for node in &mut page.nodes[start..] {
            design::read(c, node, warnings)?;
        }
        members.insert(c.id, member);
    }
    for key in roots {
        add_group(key, &groups, &members, &mut page, 0)?;
    }
    let mut occupied = HashSet::new();
    for cell in cells.iter().filter(|c| c.source.attr("edge") == "1") {
        if !matches!(cell.field("endArrow"), "" | "classic" | "block")
            || !matches!(cell.field("startArrow"), "" | "none")
            || cell.field("curved") == "1"
            || cell.field("dashed") == "1"
        {
            warnings.insert("连线外观已简化为单向实线箭头");
        }
        let parent = cell.source.attr("parent");
        let [x, y] = if let Some(i) = index.get(parent) {
            origin(&cells[*i], &cells, &index, 0)?
        } else {
            [0., 0.]
        };
        let coord = |pt: &Element| -> Res<Point> {
            Ok([
                g::round((x + value(pt.attr("x"), 0.)?) * PX),
                g::round((y + value(pt.attr("y"), 0.)?) * PX),
            ])
        };
        let mut points = vec![];
        if let Some(array) = cell.geo().and_then(|geo| geo.child("Array")) {
            for child in &array.children {
                points.push(coord(child)?);
            }
        }
        let (src, dst) = (
            nodes.get(cell.source.attr("source")),
            nodes.get(cell.source.attr("target")),
        );
        let port = |idx: &usize, dir: &str| -> Option<String> {
            let n = &page.nodes[*idx];
            let ports = g::ports(n).ok()?;
            let requested = cell.field(if dir == "in" {
                "scidrawTo"
            } else {
                "scidrawFrom"
            });
            let usable = |p: &&V| {
                (p["direction"] == dir || p["direction"] == "both")
                    && (dir != "in" || !occupied.contains(&(n["id"].clone(), p["id"].clone())))
            };
            let all = ports.as_array()?;
            let found = all
                .iter()
                .filter(usable)
                .find(|p| p["id"] == requested)
                .or_else(|| all.iter().find(usable))?;
            found["id"].as_str().map(str::to_owned)
        };
        let from =
            src.and_then(|idx| port(idx, "out").map(|name| json!([page.nodes[*idx]["id"], name])));
        let to =
            dst.and_then(|idx| port(idx, "in").map(|name| json!([page.nodes[*idx]["id"], name])));
        let color = cell.rgb("strokeColor", g::INK, warnings);
        let stroke = cell.stroke_pt(warnings)?;
        if !cell.text.is_empty() {
            warnings.insert("连线标签已转换为独立文本");
        }
        let endpoint = |side: &str, node_index: Option<&usize>| -> Res<Point> {
            if let Some(idx) = node_index {
                let [x, y, w, h] = rect(&page.nodes[*idx])?;
                return Ok([x + if side == "sourcePoint" { w } else { 0. }, y + h / 2.]);
            }
            let key = cell.source.attr(if side == "sourcePoint" {
                "source"
            } else {
                "target"
            });
            if let Some(group) = index.get(key).map(|i| &cells[*i]).filter(|c| c.group()) {
                let [x, y] = origin(group, &cells, &index, 0)?;
                return Ok([
                    (x + if side == "sourcePoint" {
                        group.num("width")?
                    } else {
                        0.
                    }) * PX,
                    (y + group.num("height")? / 2.) * PX,
                ]);
            }
            let pt = cell
                .geo()
                .and_then(|g| g.children.iter().find(|c| c.attr("as") == side))
                .ok_or("draw.io 连线缺少有效端点")?;
            coord(pt)
        };
        let start = endpoint("sourcePoint", src)?;
        let end = endpoint("targetPoint", dst)?;
        match (to, from) {
            (Some(to), Some(from)) if src != dst && points.len() <= 32 => {
                if page.edges.len() >= 3000 {
                    return Err("单张画板最多导入 3000 条连线".into());
                }
                occupied.insert((to[0].clone(), to[1].clone()));
                let mut edge = json!({"id":id(),"from":from,"to":to,"points":points,"routing":if points.is_empty(){"auto"}else{"manual"},"locked":false,"color":color});
                if let Some(width) = stroke {
                    edge["strokePt"] = width.into();
                }
                page.edges.push(edge);
            }
            _ => {
                points.insert(0, start);
                points.push(end);
                Path::polygon(&points, false).draw(
                    &mut page,
                    Affine::ID,
                    "连线路径",
                    None,
                    Some(&color),
                    stroke.map_or(0.32, |pt| (pt * g::PT).min(20.)),
                )?;
                warnings.insert("无法绑定端口的连线已转换为独立矢量路径");
            }
        }
        if !cell.text.is_empty() {
            let cx = (start[0] + end[0]) / 2.;
            let cy = (start[1] + end[1]) / 2.;
            let w = (cell.text.chars().count() as f64 * 2.).clamp(6., 80.);
            page.node(
                "core.text",
                &cell.text,
                [cx - w / 2., cy - 5., w, 4.],
                json!({"text":cell.text}),
                json!({"size":8,"ink":color}),
            )?;
        }
    }
    page.finish(warnings)
}

// Normally routing is deferred to scene validation. A diagram can legally
// overlap objects or cross a waypoint that would block native routing.
// First relax those waypoints. Retain the original geometry as an editable
// path if even automatic routing cannot reach the destination.
pub(super) fn repair_routes(page: &mut Page, content: &mut V, warnings: &mut Warnings) -> Res<()> {
    for _ in 0..3 {
        match g::board_routes(content) {
            Ok(_) => return Ok(()),
            Err(e) if e["code"] != "LAYOUT_BLOCKED" => return Err(error(e)),
            _ => {}
        }
        let mut next = Vec::new();
        let edges = content["edges"].take();
        for edge in edges.as_array().unwrap() {
            if g::route(content, edge).is_ok() {
                next.push(edge.clone());
                continue;
            }
            if edge["routing"] == "manual" {
                let mut auto = edge.clone();
                auto["routing"] = "auto".into();
                auto["points"] = json!([]);
                if g::route(content, &auto).is_ok() {
                    warnings.insert("部分折点被遮挡，已改为自动布线");
                    next.push(auto);
                    continue;
                }
            }
            let coords = |v: &V| -> Point { [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()] };
            let end = |k: &str, dir: &str| -> Res<Point> {
                let n = content["nodes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|n| n["id"] == edge[k][0])
                    .ok_or("连线端点无效")?;
                Ok(coords(
                    &g::endpoint(n, edge[k][1].as_str().unwrap(), dir).map_err(error)?,
                ))
            };
            let mut points = vec![end("from", "out")?];
            points.extend(edge["points"].as_array().unwrap().iter().map(coords));
            points.push(end("to", "in")?);
            Path::polygon(&points, false).draw(
                page,
                Affine::ID,
                "连线路径",
                None,
                edge["color"].as_str(),
                edge["strokePt"]
                    .as_f64()
                    .map_or(0.32, |pt| (pt * g::PT).min(20.)),
            )?;
            warnings.insert("被遮挡、无法自动布线的连线已转换为独立矢量路径");
        }
        content["edges"] = next.into();
        if content["nodes"].as_array().unwrap().len() + page.nodes.len() > 1000 {
            return Err("连线路径转换后超出每页 1000 个对象的限制".into());
        }
        for n in page.nodes.drain(..) {
            for (axis, size, bound) in [("x", "w", "widthMm"), ("y", "h", "heightMm")] {
                let end =
                    n["frameMm"][axis].as_f64().unwrap() + n["frameMm"][size].as_f64().unwrap();
                let current = content["boards"][0][bound].as_f64().unwrap();
                if end > current && end > 1000.0001 {
                    return Err("连线路径超出画板限制".into());
                }
                if end > current {
                    content["boards"][0][bound] = g::round(end).into()
                }
            }
            content["order"]
                .as_array_mut()
                .unwrap()
                .push(n["id"].clone());
            content["nodes"].as_array_mut().unwrap().push(n);
        }
    }
    Ok(())
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn px(mm: f64) -> f64 {
    g::round(mm / PX)
}
fn geometry(out: &mut String, frame: [f64; 4], owner: Point) {
    let [x, y, w, h] = frame;
    write!(
        out,
        r#"<mxGeometry x="{}" y="{}" width="{}" height="{}" as="geometry"/></mxCell>"#,
        px(x - owner[0]),
        px(y - owner[1]),
        px(w),
        px(h)
    )
    .unwrap();
}
fn pen_style(style: &V) -> String {
    style["strokePt"]
        .as_f64()
        .map(|pt| format!("strokeWidth={};", pt / 0.75))
        .unwrap_or_default()
}
fn shape(n: &V) -> Res<(String, String)> {
    let ty = n["type"].as_str().ok_or("缺少图形类型")?;
    let style = &n["overrides"];
    let get = |k: &str, default: &str| {
        style[k]
            .as_str()
            .and_then(color)
            .unwrap_or_else(|| default.to_owned())
    };
    let ink = get("ink", g::INK);
    let fill = get("fill", "#EDF3FA");
    let stroke = get("accent", g::BLUE);
    let size = style["size"].as_f64().unwrap_or(8.) / 0.75;
    let numeric = style["weight"].as_u64().unwrap_or(400);
    let weight = usize::from(numeric >= 600);
    let mut pen = pen_style(style);
    design::write(n, &mut pen)?;
    if matches!(numeric, 500 | 600) {
        write!(pen, "scidrawWeight={numeric};").unwrap();
    }
    let p = &n["params"];
    let mut title = p["title"]
        .as_str()
        .or_else(|| p["text"].as_str())
        .or_else(|| p["tex"].as_str())
        .unwrap_or_default()
        .to_owned();
    let geometry = match ty {
        "core.shape" | "core.ellipse" if p["shape"] == "ellipse" => "ellipse".into(),
        "core.shape" | "core.ellipse" => "rounded=0;scidrawShape=rect".into(),
        "core.block" => {
            let mut tag = String::from("rounded=1;scidrawBlock=1");
            for (name, field) in [("scidrawInputs", "inputs"), ("scidrawOutputs", "outputs")] {
                if let Some(ports) = p.get(field) {
                    write!(
                        tag,
                        ";{name}={}",
                        utf8_percent_encode(&ports.to_string(), NON_ALPHANUMERIC)
                    )
                    .unwrap();
                }
            }
            tag
        }
        "core.text" | "core.math" => "text".into(),
        "core.lib-diamond" => "rhombus".into(),
        "core.lib-circle" => "ellipse;scidrawShape=circle".into(),
        "core.lib-square" => "rounded=0;scidrawShape=square".into(),
        "core.lib-rounded-square" => "rounded=1;scidrawShape=rounded-square".into(),
        "core.lib-round-rect" => "rounded=1;scidrawShape=round-rect".into(),
        "core.vector" => {
            g::validate_params(n, None).map_err(error)?;
            let data = utf8_percent_encode(&p.to_string(), NON_ALPHANUMERIC).to_string();
            let mut local = n.clone();
            local["frameMm"]["x"] = 0.into();
            local["frameMm"]["y"] = 0.into();
            let parts = g::node_parts(&local).map_err(error)?;
            let path = parts[0]["d"].as_str().unwrap();
            let a = if p["stroke"] == true { &stroke } else { "none" };
            let f = if p["fill"] == true { &fill } else { "none" };
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}" preserveAspectRatio="none"><path d="{path}" fill="{f}" stroke="{a}" stroke-width="{}"/></svg>"#,
                n["frameMm"]["w"], n["frameMm"]["h"], parts[0]["sw"]
            );
            format!(
                "shape=image;imageAspect=0;scidrawVector={data};image=data:image/svg+xml,{}",
                BASE64_STANDARD.encode(svg)
            )
        }
        k if k.starts_with("core.lib-") => {
            let slug = &k[9..];
            match slug {
                "triangle" | "cylinder" | "hexagon" | "parallelogram" | "cloud" | "trapezoid"
                | "document" => format!("shape={slug}"),
                _ => {
                    if title.is_empty() {
                        title = n["name"].as_str().unwrap_or(k).into()
                    }
                    "rounded=0".into()
                }
            }
        }
        _ => {
            if title.is_empty() {
                title = n["name"].as_str().unwrap_or(ty).into()
            }
            "rounded=0".into()
        }
    };
    Ok((title,format!("{geometry};html=0;whiteSpace=wrap;fillColor={fill};strokeColor={stroke};fontColor={ink};fontSize={size};fontStyle={weight};{pen}")))
}
fn page_xml(out: &mut String, name: &str, p: &V) -> Res<()> {
    let board = &p["boards"][0];
    let w = px(board["widthMm"].as_f64().ok_or("画板宽度无效")?);
    let h = px(board["heightMm"].as_f64().ok_or("画板高度无效")?);
    write!(out,r#"<diagram id="{}" name="{}"><mxGraphModel page="1" pageScale="1" pageWidth="{w}" pageHeight="{h}"><root><mxCell id="0"/><mxCell id="1" parent="0"/>"#,id(),escape(name)).unwrap();
    let nodes: HashMap<_, _> = p["nodes"]
        .as_array()
        .ok_or("缺少节点")?
        .iter()
        .map(|n| (n["id"].as_str().unwrap_or_default(), n))
        .collect();
    let groups = p["groups"].as_array().map_or(&[][..], Vec::as_slice);
    let mut owners = HashMap::new();
    for group in groups {
        let key = group["id"].as_str().ok_or("编组 ID 无效")?;
        for member in group["members"].as_array().ok_or("编组成员无效")? {
            owners.insert(member.as_str().ok_or("编组对象无效")?, key);
        }
    }
    let mut bounds = HashMap::new();
    for (key, node) in &nodes {
        let frame = rect(node)?;
        let [x, y, w, h] = frame;
        let mut owner = *key;
        let mut depth = 0;
        while let Some(&k) = owners.get(owner) {
            depth += 1;
            if depth > groups.len() {
                return Err("编组引用循环".into());
            }
            let b = bounds.entry(k).or_insert(frame);
            let right = (b[0] + b[2]).max(x + w);
            let bottom = (b[1] + b[3]).max(y + h);
            b[0] = b[0].min(x);
            b[1] = b[1].min(y);
            b[2] = right - b[0];
            b[3] = bottom - b[1];
            owner = k;
        }
    }
    let start = |out: &mut String, key: &str, title: &str, style: &str, frame: [f64; 4]| {
        let (parent, origin) = owners
            .get(key)
            .map(|k| (format!("n-{k}"), [bounds[k][0], bounds[k][1]]))
            .unwrap_or_else(|| ("1".into(), [0., 0.]));
        write!(
            out,
            r#"<mxCell id="n-{}" parent="{}" vertex="1" value="{}" style="{}">"#,
            escape(key),
            escape(&parent),
            escape(title),
            escape(style)
        )
        .unwrap();
        geometry(out, frame, origin)
    };
    for group in groups {
        let key = group["id"].as_str().unwrap();
        start(
            out,
            key,
            "",
            "group;html=0;",
            *bounds.get(key).ok_or("空编组")?,
        );
    }
    for key in p["order"].as_array().ok_or("缺少图层顺序")? {
        let key = key.as_str().ok_or("无效对象标识")?;
        let node = nodes.get(key).ok_or("未知图形")?;
        let (title, style) = shape(node)?;
        start(out, key, &title, &style, rect(node)?);
        if out.len() > LIMIT {
            return Err("draw.io 导出文件超过 8 MiB".into());
        }
    }
    for edge in p["edges"].as_array().ok_or("缺少连线")? {
        let from = &edge["from"];
        let to = &edge["to"];
        let field = |v: &V| escape(v.as_str().unwrap_or_default());
        let pen = pen_style(edge);
        write!(out,r#"<mxCell id="e-{}" edge="1" parent="1" source="n-{}" target="n-{}" style="edgeStyle=orthogonalEdgeStyle;endArrow=block;html=0;strokeColor={};{pen}scidrawFrom={};scidrawTo={};"><mxGeometry relative="1" as="geometry">"#,field(&edge["id"]),field(&from[0]),field(&to[0]),escape(edge["color"].as_str().unwrap_or(g::INK)),field(&from[1]),field(&to[1])).unwrap();
        if let Some(points) = edge["points"].as_array().filter(|pts| !pts.is_empty()) {
            out.push_str(r#"<Array as="points">"#);
            for pt in points {
                write!(
                    out,
                    r#"<mxPoint x="{}" y="{}"/>"#,
                    px(pt[0].as_f64().ok_or("折点无效")?),
                    px(pt[1].as_f64().ok_or("折点无效")?)
                )
                .unwrap();
            }
            out.push_str("</Array>");
        }
        out.push_str("</mxGeometry></mxCell>");
    }
    out.push_str("</root></mxGraphModel></diagram>");
    Ok(())
}
pub fn write(doc: &V) -> Res<Vec<u8>> {
    let mut out = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><mxfile host="SciDraw" compressed="false">"#,
    );
    if let Some(pages) = doc["pages"].as_array().filter(|a| !a.is_empty()) {
        for page in pages {
            page_xml(
                &mut out,
                page["name"].as_str().unwrap_or("画板"),
                page.get("content").unwrap_or(doc),
            )?;
        }
    } else {
        page_xml(&mut out, doc["title"].as_str().unwrap_or("画板"), doc)?
    }
    out.push_str("</mxfile>");
    if out.len() > LIMIT {
        return Err("draw.io 导出文件超过 8 MiB".into());
    }
    Ok(out.into_bytes())
}

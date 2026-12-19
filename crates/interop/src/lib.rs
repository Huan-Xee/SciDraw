//! Editable, offline interchange. Parsing creates ordinary local nodes; no
//! external document, renderer or URL lives in the resulting project.
mod drawio;
mod path;
mod svg;
mod xml;
use scidraw_geometry as g;
use serde_json::{json, Value as V};
use std::collections::BTreeSet;
use uuid::Uuid;

const LIMIT: usize = 8 * 1024 * 1024;
const PX: f64 = 25.4 / 96.;
type Res<T> = Result<T, String>;
type Warnings = BTreeSet<&'static str>;
fn id() -> String {
    Uuid::new_v4().to_string()
}
fn label(s: &str) -> String {
    let mut out = String::new();
    for word in s.split_whitespace() {
        if !out.is_empty() {
            out.push(' ')
        }
        out.push_str(word);
    }
    out
}
fn clean_name(s: &str) -> String {
    let mut name = label(s);
    if name.encode_utf16().count() > 200 {
        name = name.chars().take(100).collect();
    }
    name
}
fn error(e: V) -> String {
    e["message"].as_str().unwrap_or("无法读取图形").to_owned()
}
fn value(s: &str, fallback: f64) -> Res<f64> {
    if s.trim().is_empty() {
        return Ok(fallback);
    }
    s.trim()
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && x.abs() <= 1e7)
        .ok_or_else(|| "坐标或尺寸无效".into())
}

pub fn import(data: &[u8], format: &str) -> Res<V> {
    let root = xml::parse(data)?;
    let mut warnings = Warnings::new();
    let format = format.trim().trim_start_matches('.').to_ascii_lowercase();
    let pages = match (format.as_str(), root.tag.as_str()) {
        ("svg" | "xml" | "" | "auto", "svg") => svg::read(&root, &mut warnings).map(|p| vec![p])?,
        ("drawio" | "xml" | "" | "auto", "mxfile" | "mxGraphModel" | "diagram") => {
            drawio::read(&root, &mut warnings)?
        }
        _ => return Err("请选择 SVG、draw.io 或 mxGraph XML 图稿".into()),
    };
    if pages.is_empty()
        || pages
            .iter()
            .all(|p| p["content"]["nodes"].as_array().is_none_or(Vec::is_empty))
    {
        return Err("文件中没有可导入的矢量图形或文字".into());
    }
    let result = json!({"pages":pages,"warnings":warnings});
    if serde_json::to_vec(&result)
        .map_err(|_| "文件转换失败")?
        .len()
        > LIMIT
    {
        return Err("导入后的工程超过 8 MiB，请拆分图稿".into());
    }
    Ok(result)
}

pub fn drawio(doc: &V) -> Res<Vec<u8>> {
    drawio::write(doc)
}

struct Page {
    id: String,
    name: String,
    w: f64,
    h: f64,
    nodes: Vec<V>,
    edges: Vec<V>,
    groups: Vec<V>,
    catalog: V,
    path_bytes: usize,
}
impl Page {
    fn new(name: &str, w: f64, h: f64) -> Res<Self> {
        if ![w, h]
            .iter()
            .all(|x| x.is_finite() && *x >= 0. && *x <= 1000.0001)
        {
            return Err("画板尺寸超出 1000 mm，请先缩小图稿".into());
        }
        Ok(Self {
            id: id(),
            name: clean_name(name),
            w,
            h,
            nodes: vec![],
            edges: vec![],
            groups: vec![],
            catalog: g::catalog(&json!([])).map_err(error)?,
            path_bytes: 0,
        })
    }
    fn node(&mut self, ty: &str, name: &str, frame: [f64; 4], params: V, style: V) -> Res<String> {
        if self.nodes.len() >= 1000 {
            return Err("单张画板最多导入 1000 个图形".into());
        }
        let [x, y, w, h] = frame.map(g::round);
        if ![x, y, w, h]
            .iter()
            .all(|n| n.is_finite() && n.abs() <= 1000.)
            || w < 0.
            || h < 0.
        {
            return Err("图形位置或尺寸超出限制".into());
        }
        let item = if ty == "core.vector" || ty.starts_with("core.lib-") {
            g::get(ty).ok_or("需要的内置图形不存在")?
        } else {
            self.catalog
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["type"] == ty)
                .ok_or("未知的图形类型")?
        };
        let key = id();
        let mut node =
            g::make_node(item, &json!([x, y]), &params, &key, &self.id).map_err(error)?;
        node["frameMm"]["w"] = w.max(0.05).into();
        node["frameMm"]["h"] = h.max(0.05).into();
        node["overrides"] = style;
        let name = clean_name(name);
        if !name.is_empty() {
            node["name"] = name.into()
        }
        self.nodes.push(node);
        Ok(key)
    }
    fn group(&mut self, members: Vec<String>) -> Option<String> {
        if members.len() < 2 {
            return members.into_iter().next();
        }
        let key = id();
        self.groups.push(json!({"id":key,"members":members}));
        Some(key)
    }
    fn finish(mut self, warnings: &mut Warnings) -> Res<V> {
        let (mut minx, mut miny, mut maxx, mut maxy) =
            (0f64, 0f64, g::round(self.w), g::round(self.h));
        for n in &self.nodes {
            let [x, y, w, h] = rect(n)?;
            minx = minx.min(x);
            miny = miny.min(y);
            maxx = maxx.max(x + w);
            maxy = maxy.max(y + h);
        }
        for e in &self.edges {
            for p in e["points"].as_array().unwrap() {
                let x = p[0].as_f64().unwrap();
                let y = p[1].as_f64().unwrap();
                minx = minx.min(x);
                miny = miny.min(y);
                maxx = maxx.max(x);
                maxy = maxy.max(y);
            }
        }
        let w = g::round(maxx - minx).max(10.);
        let h = g::round(maxy - miny).max(10.);
        if w > 1000. || h > 1000. {
            return Err("转换后图形超出 1000 mm，请先缩小图稿".into());
        }
        if (self.w > 0. && (self.w - w).abs() > 0.001)
            || (self.h > 0. && (self.h - h).abs() > 0.001)
        {
            warnings.insert("画板已扩大以完整容纳导入对象");
        }
        if minx < 0. || miny < 0. {
            for n in &mut self.nodes {
                let [x, y, ..] = rect(n)?;
                n["frameMm"]["x"] = g::round(x - minx).into();
                n["frameMm"]["y"] = g::round(y - miny).into();
            }
            for e in &mut self.edges {
                for p in e["points"].as_array_mut().unwrap() {
                    *p = json!([
                        g::round(p[0].as_f64().unwrap() - minx),
                        g::round(p[1].as_f64().unwrap() - miny)
                    ]);
                }
            }
        }
        let order: Vec<_> = self.nodes.iter().map(|n| n["id"].clone()).collect();
        let mut content = json!({"boards":[{"id":self.id,"widthMm":w,"heightMm":h,"profile":"imported"}],"order":order});
        content["nodes"] = std::mem::take(&mut self.nodes).into();
        content["edges"] = std::mem::take(&mut self.edges).into();
        drawio::repair_routes(&mut self, &mut content, warnings)?;
        if !self.groups.is_empty() {
            content["groups"] = self.groups.into()
        }
        g::scene(&content).map_err(error)?;
        let name = if self.name.is_empty() {
            "导入画板"
        } else {
            &self.name
        };
        let board = &content["boards"][0];
        Ok(
            json!({"id":self.id,"name":name,"widthMm":board["widthMm"],"heightMm":board["heightMm"],"content":content}),
        )
    }
}
fn rect(n: &V) -> Res<[f64; 4]> {
    let mut f = [0.; 4];
    for (i, k) in ["x", "y", "w", "h"].iter().enumerate() {
        f[i] = n["frameMm"][k].as_f64().ok_or("缺少对象位置")?;
    }
    Ok(f)
}
fn color(raw: &str) -> Option<String> {
    let lower = raw.trim().to_ascii_lowercase();
    let c = lower.as_str();
    if let Some(s) = c
        .strip_prefix('#')
        .filter(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return match s.len() {
            3 => Some(
                format!("#{}", s.chars().flat_map(|v| [v, v]).collect::<String>()).to_uppercase(),
            ),
            6 => Some(c.to_uppercase()),
            _ => None,
        };
    }
    if let Some(rgb) = c.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')')) {
        let mut nums = rgb.split([',', ' ', '\t']).filter(|s| !s.is_empty());
        let mut result = String::from("#");
        for _ in 0..3 {
            let item = nums.next()?;
            let v = if let Some(percent) = item.strip_suffix('%') {
                percent.parse::<f64>().ok()? * 2.55
            } else {
                item.parse().ok()?
            };
            if !(0.0..=255.0).contains(&v) {
                return None;
            }
            result.push_str(&format!("{:02X}", v.round() as u8));
        }
        return nums.next().is_none().then_some(result);
    }
    Some(
        match c {
            "black" => "#000000",
            "white" => "#FFFFFF",
            "red" => "#FF0000",
            "green" => "#008000",
            "blue" => "#0000FF",
            "yellow" => "#FFFF00",
            "cyan" | "aqua" => "#00FFFF",
            "magenta" | "fuchsia" => "#FF00FF",
            "gray" | "grey" => "#808080",
            "silver" => "#C0C0C0",
            "lime" => "#00FF00",
            "purple" => "#800080",
            "navy" => "#000080",
            "teal" => "#008080",
            "maroon" => "#800000",
            "orange" => "#FFA500",
            "pink" => "#FFC0CB",
            "brown" => "#A52A2A",
            "olive" => "#808000",
            "lightgray" | "lightgrey" => "#D3D3D3",
            "darkgray" | "darkgrey" => "#A9A9A9",
            "gold" => "#FFD700",
            "steelblue" => "#4682B4",
            "lightblue" => "#ADD8E6",
            _ => return None,
        }
        .into(),
    )
}

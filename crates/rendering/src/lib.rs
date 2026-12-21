//! Offline SciDraw scene renderer. Input coordinates and type sizes are in mm.
//! Input is always a validated snapshot, never a WebView capture or a URL.
mod bounds;
#[cfg(target_os = "macos")]
mod ffi;
mod geometry;
#[cfg_attr(windows, path = "windows/path.rs")]
#[cfg_attr(target_os = "macos", path = "mac_path.rs")]
mod path;
mod photo;
mod publication;
#[cfg(target_os = "macos")]
mod quartz;
#[cfg(target_os = "macos")]
pub use quartz::Colors;
#[cfg(windows)]
pub use windows::Colors;
#[cfg(windows)]
#[path = "windows/raster.rs"]
pub mod raster;
#[cfg(target_os = "macos")]
pub mod raster;
#[cfg(windows)]
mod windows;
pub use publication::{preflight, print_metrics};
mod svg;
mod text;

use geometry::Part;
use serde_json::{json, Value};
use std::collections::HashSet;
pub use svg::parse_svg;

/// Keep the standard export dialog, publication check and Quartz in sync.
/// The byte estimate covers just the uncompressed RGBA surface.
pub fn png_options(width: f64, height: f64) -> Value {
    Value::Array(
        [600, 300]
            .into_iter()
            .map(|ppi| {
                let (w, h) = pixels(width, height, ppi);
                json!({"ppi":ppi,"width":w,"height":h,"bytes":w.saturating_mul(h).saturating_mul(4),
        "allowed":bitmap_fits(w,h)})
            })
            .collect(),
    )
}
fn pixels(width: f64, height: f64, ppi: u64) -> (usize, usize) {
    let px = |mm: f64| (mm * ppi as f64 / 25.4).round() as usize;
    (px(width), px(height))
}
fn bitmap_fits(w: usize, h: usize) -> bool {
    (1..=16_384).contains(&w) && (1..=16_384).contains(&h) && w * h <= 40_000_000
}
pub fn check_png_size(width: f64, height: f64, ppi: u64) -> std::result::Result<(), String> {
    let (w, h) = pixels(width, height, ppi);
    if !matches!(ppi, 300 | 600) || !bitmap_fits(w, h) {
        return Err(format!(
            "PNG 为 {w} × {h} 像素，超出导出范围。请选择可用的分辨率，或改用 PDF、SVG。"
        ));
    }
    Ok(())
}
const PT_PER_MM: f64 = 72. / 25.4;
const LIMIT: f64 = 10_000.;
type Result<T> = std::result::Result<T, Failure>;

#[derive(Debug)]
struct Failure {
    code: &'static str,
    message: String,
    id: String,
}
impl Failure {
    fn new(message: impl Into<String>, code: &'static str) -> Self {
        Self {
            message: message.into(),
            code,
            id: String::new(),
        }
    }
    fn invalid(message: impl Into<String>) -> Self {
        Self::new(message, "INVALID_GEOMETRY")
    }
    fn limit(message: &str) -> Self {
        Self::new(message, "RESOURCE_LIMIT")
    }
    fn describe(&self) -> String {
        if self.id.is_empty() {
            self.message.clone()
        } else {
            format!("{} · {}", self.id, self.message)
        }
    }
}
struct Budget {
    images: std::collections::HashMap<String, std::rc::Rc<photo::Asset>>,
    image_bytes: usize,
    path_bytes: usize,
    path_commands: usize,
    text_bytes: usize,
    dash_segments: f64,
}
impl Default for Budget {
    fn default() -> Self {
        Self {
            images: std::collections::HashMap::new(),
            image_bytes: 32 << 20,
            path_bytes: 8 << 20,
            path_commands: 300_000,
            text_bytes: 1 << 20,
            dash_segments: 500_000.,
        }
    }
}

fn number(raw: &Value, name: &str, min: f64, max: f64) -> Result<f64> {
    raw.as_f64()
        .filter(|x| (min..=max).contains(x))
        .ok_or_else(|| Failure::invalid(format!("{name} 必须是范围内的有限数值")))
}
fn coord(fields: &Value, key: &str) -> Result<f64> {
    number(&fields[key], key, -LIMIT, LIMIT)
}
fn flag(fields: &Value, key: &str) -> Result<bool> {
    match fields.get(key) {
        None => Ok(false),
        Some(raw) => raw
            .as_bool()
            .ok_or_else(|| Failure::invalid(format!("{key} 必须是布尔值"))),
    }
}
struct Scene {
    width: f64,
    height: f64,
    transparent: bool,
    parts: Vec<Part>,
    #[cfg(windows)]
    tree: resvg::usvg::Tree,
}

impl Scene {
    fn new(scene: &Value) -> Result<Self> {
        let width = number(&scene["width"], "画板宽度", 1., 5000.)?;
        let height = number(&scene["height"], "画板高度", 1., 5000.)?;
        let transparent = flag(scene, "transparent")?;
        let leaves = scene["parts"]
            .as_array()
            .filter(|parts| parts.len() <= 50_000 && parts.iter().all(Value::is_object))
            .ok_or_else(|| Failure::limit("图元列表无效或超过 50,000 项"))?;
        let mut budget = Budget::default();
        let mut parts = Vec::with_capacity(leaves.len());
        for (i, fields) in leaves.iter().enumerate() {
            let id = fields["id"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| format!("part-{i}"));
            if id.len() > 512 {
                return Err(Failure::limit("图元标识过长"));
            }
            let mut part = Part::parse(fields, &mut budget).map_err(|mut e| {
                e.id = id.clone();
                e
            })?;
            part.id = id;
            parts.push(part);
        }
        #[cfg(windows)]
        let tree = windows::layout(width, height, transparent, &mut parts)?;
        Ok(Self {
            width,
            height,
            transparent,
            parts,
            #[cfg(windows)]
            tree,
        })
    }

    fn warnings(&self, board: &str) -> Value {
        self.print_warnings(board, 1., 6., 0.25)
    }

    fn print_warnings(&self, board: &str, ratio: f64, font: f64, stroke: f64) -> Value {
        let mut seen = HashSet::new();
        let mut issues = vec![];
        for part in &self.parts {
            let b = part.bounds;
            let mut warn = |code: &'static str,
                            message: &str,
                            suggestion: &str,
                            measured: f64,
                            threshold: f64,
                            unit: &str| {
                if !seen.insert((code, part.id.as_str())) {
                    return;
                }
                issues.push(json!({"severity":"warning","code":code,"ruleId":code,"objectId":part.id,"boardId":board,
                    "message":message,"suggestion":suggestion,"measured":measured,"threshold":threshold,"unit":unit,
                    "position":{"x":b.origin.x,"y":b.origin.y,"w":b.w,"h":b.h},"autoFix":false}));
            };
            let overflow = b.overflow(self.width, self.height);
            if overflow > 0.001 {
                warn(
                    "OUT_OF_BOUNDS",
                    "图元可能在画板边缘被裁切",
                    "将图元移入画板或扩大画板",
                    overflow,
                    0.,
                    "mm",
                )
            }
            if let geometry::Shape::Label(line) = &part.shape {
                let size = line.size * PT_PER_MM * ratio;
                if size < font - 0.001 {
                    warn(
                        "SMALL_TEXT",
                        &format!("字号小于 {font} pt"),
                        "核对最终刊印字号",
                        size,
                        font,
                        "pt",
                    )
                }
            }
            let sw = part.sw * PT_PER_MM * ratio;
            if sw > 0. && sw < stroke - 0.001 {
                warn(
                    "THIN_STROKE",
                    &format!("线宽小于 {stroke} pt"),
                    "核对印刷后的线宽",
                    sw,
                    stroke,
                    "pt",
                )
            }
        }
        Value::Array(issues)
    }
}

/// Returns the original preflight array shape with rule IDs and object IDs.
pub fn check(scene: &Value) -> Value {
    let board = scene["boardId"].as_str().unwrap_or("b1");
    match Scene::new(scene) {
        Ok(s) => s.warnings(board),
        Err(e) => json!([{"severity":"error","code":e.code,"ruleId":e.code,"boardId":board,
            "objectId":e.id,"message":e.describe(),"suggestion":"请检查图元参数和文字后重新导出","autoFix":false}]),
    }
}

/// Produces verified in-memory bytes. The workspace owns path selection and file I/O.
pub fn render(scene: &Value, format: &str, ppi: u64) -> std::result::Result<Vec<u8>, String> {
    Scene::new(scene)
        .and_then(|s| match format {
            "pdf" => s.pdf(),
            "png" => s.png(ppi),
            "svg" => s.svg(),
            _ => Err(Failure::new("请选择 SVG、PDF 或 PNG", "UNSUPPORTED_FORMAT")),
        })
        .map_err(|e| e.describe())
}

/// An agent thumbnail uses the same vector layout as export, at a bounded resolution.
pub fn thumbnail(scene: &Value) -> std::result::Result<Vec<u8>, String> {
    Scene::new(scene)
        .and_then(|s| s.thumbnail())
        .map_err(|e| e.describe())
}

/// Developer-only full-palette audit. Exercise SVG and measure contrast on
/// the same white Quartz surface used by the PNG renderer, without encoding.
#[cfg(all(feature = "palette-audit", target_os = "macos"))]
pub fn palette_metrics(scene: &Value) -> std::result::Result<(u8, f64), String> {
    Scene::new(scene)
        .and_then(|s| {
            s.svg()?;
            s.contrast()
        })
        .map_err(|e| e.describe())
}

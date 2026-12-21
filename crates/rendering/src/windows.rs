//! Windows export uses the editor's validated vector scene, never a WebView
//! screenshot. Layout the generated SVG once for preflight, PDF and PNG.
use crate::{
    bounds::Rect,
    geometry::{Part, Shape},
    Failure, Result, Scene, PT_PER_MM,
};
use resvg::{tiny_skia, usvg};
use std::{
    io::Cursor,
    sync::{Arc, OnceLock},
};

fn fonts() -> Arc<usvg::fontdb::Database> {
    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            let dir = std::path::PathBuf::from(
                std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()),
            )
            .join("Fonts");
            // Keep fallback deterministic. Do not load color emoji fonts or ship
            // Windows font files with the application.
            for file in [
                "arial.ttf",
                "arialbd.ttf",
                "ariali.ttf",
                "arialbi.ttf",
                "msyh.ttc",
                "msyhbd.ttc",
                "cambria.ttc",
                "msgothic.ttc",
                "malgun.ttf",
            ] {
                if let Ok(data) = std::fs::read(dir.join(file)) {
                    db.load_font_data(data);
                }
            }
            db.set_sans_serif_family("Arial");
            Arc::new(db)
        })
        .clone()
}

fn cjk(ch: char) -> bool {
    matches!(ch as u32, 0x2e80..=0x31ff | 0x3400..=0x9fff | 0xf900..=0xfaff |
        0xff01..=0xff60 | 0x20000..=0x323af)
}

// usvg's fallback can replace the *whole* string, including Latin digits,
// with the first face that covers all its characters. Use explicit runs in
// our private layout tree. The editable SVG keeps the shared font stack.
fn windows_label(value: &str) -> String {
    use crate::svg::escape_label;
    if !value.chars().any(cjk) {
        return escape_label(value);
    }
    let han = |s: &str| {
        format!(
            r#"<tspan font-family="'Microsoft YaHei',sans-serif">{}</tspan>"#,
            escape_label(s)
        )
    };
    // Each span reshapes its entire chunk in usvg. Bound this cost for long
    // or adversarial alternating labels and keep their text in one face.
    if value.len() > 512 {
        return han(value);
    }
    let mut runs = Vec::new();
    let mut previous = None;
    for (i, ch) in value.char_indices() {
        let kind = cjk(ch);
        if previous != Some(kind) {
            if runs.len() == 16 {
                return han(value);
            }
            runs.push((i, kind));
            previous = Some(kind);
        }
    }
    runs.push((value.len(), false));
    let mut label = String::new();
    for pair in runs.windows(2) {
        let text = &value[pair[0].0..pair[1].0];
        if pair[0].1 {
            label.push_str(&han(text));
        } else {
            label.push_str(&escape_label(text));
        }
    }
    label
}

pub(super) fn layout(
    width: f64,
    height: f64,
    transparent: bool,
    parts: &mut [Part],
) -> Result<usvg::Tree> {
    let xml = crate::svg::encode(width, height, !transparent, parts, windows_label)?;
    let mut opts = usvg::Options::default();
    if parts.iter().any(|p| matches!(&p.shape, Shape::Label(_))) {
        opts.fontdb = fonts();
        opts.font_family = "Arial".into();
        let has_yahei = opts
            .fontdb
            .faces()
            .any(|f| f.post_script_name == "MicrosoftYaHei");
        let fallback = usvg::FontResolver::default_fallback_selector();
        opts.font_resolver.select_fallback = Box::new(move |ch, used, db| {
            let primary = db.face(*used.first()?)?;
            // usvg shapes the entire line once per span. Leave CJK to the
            // explicit YaHei span instead of replacing neighboring Arial.
            if has_yahei && cjk(ch) && primary.post_script_name.starts_with("Arial") {
                return None;
            }
            let mut excluded = used.to_vec();
            excluded.extend(
                db.faces()
                    .filter(|f| f.weight != primary.weight)
                    .map(|f| f.id),
            );
            fallback(ch, &excluded, db).or_else(|| fallback(ch, used, db))
        });
    }
    // This input is synthesized by the shared writer and contains only
    // internal fragments and project-owned PNG data. No resource directory.
    let tree =
        usvg::Tree::from_data(&xml, &opts).map_err(|_| Failure::invalid("无法排版当前画板"))?;
    let mut measured = vec![false; parts.len()];
    // The physical mm viewBox introduces a transform group. Text bounds
    // below that group are already in document units.
    let mut nodes = vec![tree.root()];
    while let Some(group) = nodes.pop() {
        for node in group.children() {
            if let usvg::Node::Group(nested) = node {
                nodes.push(nested);
            }
            let usvg::Node::Text(label) = node else {
                continue;
            };
            let Some(i) = label
                .id()
                .strip_prefix("part-")
                .and_then(|s| s.parse::<usize>().ok())
                .filter(|&i| i < parts.len())
            else {
                continue;
            };
            let part = &mut parts[i];
            let Shape::Label(t) = &mut part.shape else {
                continue;
            };
            let glyphs = label.layouted().iter().flat_map(|s| &s.positioned_glyphs);
            if glyphs.clone().next().is_none() || glyphs.clone().any(|g| g.id.0 == 0) {
                continue;
            }
            let b = label.flattened().bounding_box();
            t.bounds = Rect::new(
                b.x().into(),
                b.y().into(),
                b.width().into(),
                b.height().into(),
            );
            part.bounds = part.matrix.as_deref().map_or(t.bounds, |m| {
                crate::geometry::transformed_bounds(*m, t.bounds)
            });
            measured[i] = true;
        }
    }
    for (part, ok) in parts.iter().zip(measured) {
        if !ok && matches!(&part.shape,Shape::Label(t) if !t.value.trim().is_empty()) {
            let mut err =
                Failure::new("本机没有能显示此字符的字体，请检查符号", "FONT_UNAVAILABLE");
            err.id = part.id.clone();
            return Err(err);
        }
    }
    Ok(tree)
}

pub(super) fn raster_size(bytes: &[u8]) -> Result<[usize; 2]> {
    let bad = || Failure::invalid("照片数据无法解码");
    let mut reader = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .map_err(|_| bad())?;
    let mut buffer = vec![
        0;
        reader
            .output_buffer_size()
            .filter(|&n| n <= 128 << 20)
            .ok_or_else(bad)?
    ];
    let info = reader.next_frame(&mut buffer).map_err(|_| bad())?;
    Ok([info.width as usize, info.height as usize])
}

pub(super) struct FontReport {
    pub total: usize,
    pub embedded: usize,
}

/// Board-only, opaque sRGB preview. Never sample the screen or WebView.
pub struct Colors {
    pixels: tiny_skia::Pixmap,
    board: [f64; 2],
}
impl Colors {
    pub fn render(scene: &serde_json::Value) -> std::result::Result<Self, String> {
        let scene = Scene::new(scene).map_err(|e| e.describe())?;
        let zoom = (2048. / scene.width.max(scene.height)).min(25.);
        let side = |mm: f64| (mm * zoom).ceil().clamp(1., 2048.) as usize;
        let pixels = scene
            .draw_pixels(side(scene.width), side(scene.height), true)
            .map_err(|e| e.describe())?;
        Ok(Self {
            pixels,
            board: [scene.width, scene.height],
        })
    }

    pub fn sample(&self, point: [f64; 2]) -> Option<String> {
        let index = |i: usize, pixels: u32| {
            (0.0..=self.board[i])
                .contains(&point[i])
                .then(|| ((point[i] / self.board[i] * pixels as f64) as u32).min(pixels - 1))
        };
        let p = self.pixels.pixel(
            index(0, self.pixels.width())?,
            index(1, self.pixels.height())?,
        )?;
        Some(format!("#{:02X}{:02X}{:02X}", p.red(), p.green(), p.blue()))
    }
}
impl Scene {
    pub(super) fn proof_pdf(&self) -> Result<(Vec<u8>, FontReport)> {
        // SVG lengths in millimetres are converted to CSS pixels at 96 dpi.
        let data = svg2pdf::to_pdf(
            &self.tree,
            svg2pdf::ConversionOptions {
                embed_text: true,
                ..Default::default()
            },
            svg2pdf::PageOptions { dpi: 96. },
        )
        .map_err(|e| Failure::new(format!("PDF 输出失败：{e}"), "EXPORT_FAILED"))?;
        let photos = self
            .parts
            .iter()
            .any(|p| matches!(p.shape, Shape::Image(_)));
        let has_text = self
            .parts
            .iter()
            .any(|p| matches!(&p.shape,Shape::Label(t) if !t.value.trim().is_empty()));
        let report = verify_pdf(&data, self.width, self.height, photos, has_text)?;
        Ok((data, report))
    }
    pub(super) fn pdf(&self) -> Result<Vec<u8>> {
        Ok(self.proof_pdf()?.0)
    }
    pub(super) fn thumbnail(&self) -> Result<Vec<u8>> {
        let ppi = ((960. * 25.4 / self.width.max(self.height)).floor() as u64).clamp(1, 144);
        self.encode_png(ppi)
    }
    pub(super) fn png(&self, ppi: u64) -> Result<Vec<u8>> {
        crate::check_png_size(self.width, self.height, ppi)
            .map_err(|e| Failure::new(e, "RESOURCE_LIMIT"))?;
        self.encode_png(ppi)
    }
    fn draw_pixels(&self, w: usize, h: usize, white: bool) -> Result<tiny_skia::Pixmap> {
        if !crate::bitmap_fits(w, h) {
            return Err(Failure::limit("PNG 位图尺寸超限"));
        }
        let mut pixmap = tiny_skia::Pixmap::new(w as u32, h as u32)
            .ok_or_else(|| Failure::new("无法创建位图", "EXPORT_FAILED"))?;
        if white {
            pixmap.fill(tiny_skia::Color::WHITE);
        }
        let size = self.tree.size();
        let scale =
            tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height());
        resvg::render(&self.tree, scale, &mut pixmap.as_mut());
        Ok(pixmap)
    }
    fn encode_png(&self, ppi: u64) -> Result<Vec<u8>> {
        let (w, h) = crate::pixels(self.width, self.height, ppi);
        let invalid = || Failure::new("PNG 编码或尺寸校验失败", "EXPORT_INVALID");
        let mut rgba = self.draw_pixels(w, h, false)?.take();
        if self.transparent {
            // tiny-skia uses premultiplied RGBA while PNG stores straight alpha.
            for pixel in rgba.as_chunks_mut::<4>().0 {
                let a = u32::from(pixel[3]);
                if a > 0 && a < 255 {
                    for c in &mut pixel[..3] {
                        *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
                    }
                }
            }
        }
        let mut data = Vec::new();
        let ppm = (ppi as f64 / 0.0254).round() as u32;
        let dims = png::PixelDimensions {
            xppu: ppm,
            yppu: ppm,
            unit: png::Unit::Meter,
        };
        let mut encoder = png::Encoder::new(&mut data, w as u32, h as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        encoder.set_pixel_dims(Some(dims));
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().map_err(|_| invalid())?;
        writer.write_image_data(&rgba).map_err(|_| invalid())?;
        writer.finish().map_err(|_| invalid())?;
        let check = png::Decoder::new(Cursor::new(&data))
            .read_info()
            .map_err(|_| invalid())?;
        if check.info().size() != (w as u32, h as u32)
            || !check
                .info()
                .pixel_dims
                .is_some_and(|d| d.xppu == ppm && d.yppu == ppm && d.unit == png::Unit::Meter)
        {
            return Err(invalid());
        }
        Ok(data)
    }
}

// A postcondition on the pinned pdf-writer output, not a PDF importer.
// Its page and font dictionaries are uncompressed, one key per line.
fn verify_pdf(
    data: &[u8],
    width: f64,
    height: f64,
    photos: bool,
    text: bool,
) -> Result<FontReport> {
    let invalid = || Failure::new("PDF 页框、字体或图像校验失败", "EXPORT_INVALID");
    let mut report = FontReport {
        total: 0,
        embedded: 0,
    };
    let mut image = false;
    let mut pages = 0;
    let mut boxes = 0;
    for line in data.split(|&b| b == b'\n') {
        let Ok(line) = std::str::from_utf8(line) else {
            continue;
        };
        let line = line.trim();
        if line == "/Type /Page" {
            pages += 1;
        }
        if line == "/Type /FontDescriptor" {
            report.total += 1;
        }
        if line.starts_with("/FontFile") {
            report.embedded += 1;
        }
        if line == "/Subtype /Image" {
            image = true;
        }
        if let Some(coords) = line
            .strip_prefix("/MediaBox [")
            .and_then(|s| s.strip_suffix(']'))
        {
            let values = coords
                .split_whitespace()
                .map(str::parse::<f64>)
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|_| invalid())?;
            if values.len() != 4
                || (values[2] - values[0] - width * PT_PER_MM).abs() >= 0.1 * PT_PER_MM
                || (values[3] - values[1] - height * PT_PER_MM).abs() >= 0.1 * PT_PER_MM
            {
                return Err(invalid());
            }
            boxes += 1;
        }
    }
    if pages != 1
        || boxes != 1
        || image != photos
        || (text && report.total == 0)
        || report.embedded != report.total
    {
        return Err(invalid());
    }
    Ok(report)
}

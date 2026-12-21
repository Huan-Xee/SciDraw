//! A single draw pass shared by the vector PDF and physical-size PNG outputs.
//! Nothing uses the editor's backing scale factor or screen capture.
use crate::{
    ffi::*,
    geometry::{Part, Shape},
    Failure, Result, Scene, PT_PER_MM,
};
use core_foundation_sys::{
    base::CFGetTypeID,
    dictionary::CFDictionaryGetValue,
    number::{kCFNumberFloat64Type, CFNumberGetTypeID, CFNumberGetValue},
};
use std::{
    ffi::{c_char, c_void, CStr},
    ptr::{null, null_mut},
};

// Restrict a transparency layer to the ink on this page. A single small
// icon should never allocate a second full-resolution page bitmap.
unsafe fn layer(c: Ref, parts: &[Part], alpha: f64, board: [f64; 2], paint: impl FnOnce()) {
    if alpha >= 1. {
        paint();
        return;
    }
    if alpha <= 0. {
        return;
    }
    let (mut x, mut y, mut right, mut bottom) = (board[0], board[1], 0_f64, 0_f64);
    for p in parts {
        let b = p.bounds.expand(0.5);
        x = x.min(b.origin.x);
        y = y.min(b.origin.y);
        right = right.max(b.origin.x + b.w);
        bottom = bottom.max(b.origin.y + b.h);
    }
    let (x, y) = (x.max(0.), y.max(0.));
    let (w, h) = (right.min(board[0]) - x, bottom.min(board[1]) - y);
    if w <= 0. || h <= 0. {
        return;
    }
    CGContextSaveGState(c);
    CGContextSetAlpha(c, alpha);
    CGContextBeginTransparencyLayerWithRect(c, Rect::new(x, y, w, h), null());
    paint();
    CGContextEndTransparencyLayer(c);
    CGContextRestoreGState(c);
}
impl Scene {
    /// SAFETY: the caller owns a live CGContext for the whole draw pass.
    unsafe fn draw(&self, c: Ref, width: f64, height: f64, clear: bool) {
        CGContextSaveGState(c);
        let frame = Rect::new(0., 0., width, height);
        if clear {
            CGContextClearRect(c, frame)
        } else {
            CGContextSetGrayFillColor(c, 1., 1.);
            CGContextFillRect(c, frame);
        }
        CGContextSetShouldAntialias(c, true);
        CGContextSetLineJoin(c, 1); // round
        CGContextSetLineCap(c, 0); // butt
        CGContextTranslateCTM(c, 0., height);
        CGContextScaleCTM(c, width / self.width, -height / self.height);
        let board = [self.width, self.height];
        for node in self
            .parts
            .chunk_by(|a, b| a.id == b.id && a.opacity == b.opacity)
        {
            layer(c, node, node[0].opacity, board, || {
                for parts in node.chunk_by(|a, b| a.shade == b.shade) {
                    layer(c, parts, parts[0].shade.unwrap_or(1.), board, || {
                        for part in parts {
                            self.draw_part(c, part);
                        }
                    });
                }
            });
        }
        CGContextRestoreGState(c);
    }

    unsafe fn draw_part(&self, c: Ref, part: &Part) {
        CGContextSaveGState(c);
        if let Some(m) = part.matrix.as_deref() {
            CGContextConcatCTM(c, *m);
        }
        if let Some(color) = &part.fill.color {
            CGContextSetFillColorWithColor(c, color.ptr());
        }
        match &part.shape {
            Shape::Image(photo) => photo.draw(c),
            Shape::Label(label) => label.draw(c, self.height),
            Shape::Path { raw, .. } => {
                if let Some(color) = part.stroke.color.as_ref().filter(|_| part.sw > 0.) {
                    CGContextSetStrokeColorWithColor(c, color.ptr());
                    CGContextSetLineWidth(c, part.sw);
                    if !part.dash.is_empty() {
                        CGContextSetLineDash(c, 0., part.dash.as_ptr(), part.dash.len());
                    }
                }
                if let Some(gradient) = part.gradient.as_deref() {
                    CGContextSaveGState(c);
                    CGContextAddPath(c, raw.ptr());
                    CGContextClip(c);
                    // Extend both end stops for paths whose ink is
                    // slightly outside the original layout rectangle.
                    CGContextDrawLinearGradient(
                        c,
                        gradient.raw.ptr(),
                        gradient.start,
                        gradient.end,
                        3,
                    );
                    CGContextRestoreGState(c);
                }
                const FILL: i32 = 0;
                const STROKE: i32 = 2;
                const FILL_STROKE: i32 = 3;
                let mode = match (
                    part.fill.color.is_some() && part.gradient.is_none(),
                    part.sw > 0.,
                ) {
                    (true, true) => Some(FILL_STROKE),
                    (true, false) => Some(FILL),
                    (false, true) => Some(STROKE),
                    _ => None,
                };
                if let Some(mode) = mode {
                    CGContextAddPath(c, raw.ptr());
                    CGContextDrawPath(c, mode);
                }
            }
        }
        CGContextRestoreGState(c);
    }

    pub fn pdf(&self) -> Result<Vec<u8>> {
        self.proof_pdf()?.0.bytes()
    }

    pub(super) fn proof_pdf(&self) -> Result<(Output, FontReport)> {
        let data = Output::new()?;
        let frame = Rect::new(0., 0., self.width * PT_PER_MM, self.height * PT_PER_MM);
        let creator = Owned::string("SciDraw")?;
        // SAFETY: data outlives its consumer, and the page and document are
        // both closed before reading the immutable bytes back.
        unsafe {
            let metadata = Owned::dict([(kCGPDFContextCreator, creator.ptr())])?;
            let consumer = Owned::take(CGDataConsumerCreateWithCFData(data.ptr()))?;
            let context = Owned::take(CGPDFContextCreate(consumer.ptr(), &frame, metadata.ptr()))
                .map_err(|_| Failure::new("无法创建 PDF 绘图上下文", "EXPORT_FAILED"))?;
            CGPDFContextBeginPage(context.ptr(), null());
            self.draw(context.ptr(), frame.w, frame.h, false);
            CGPDFContextEndPage(context.ptr());
            CGPDFContextClose(context.ptr());
        }
        let photos = self
            .parts
            .iter()
            .any(|p| matches!(p.shape, Shape::Image(_)));
        let report = verify_pdf(&data, frame, photos)?;
        Ok((data, report))
    }

    pub fn png(&self, ppi: u64) -> Result<Vec<u8>> {
        if !matches!(ppi, 300 | 600) {
            return Err(Failure::new("支持 300 或 600 ppi", "INVALID_PPI"));
        }
        self.encode_png(ppi)
    }

    pub(super) fn thumbnail(&self) -> Result<Vec<u8>> {
        // 10..1000 mm boards. Cap the longest side at 960px before
        // allocating a bitmap, with a maximum of 144ppi on small selections.
        let ppi = ((960. * 25.4 / self.width.max(self.height)).floor() as u64).clamp(1, 144);
        self.encode_png(ppi)
    }

    fn encode_png(&self, ppi: u64) -> Result<Vec<u8>> {
        let (w, h) = super::pixels(self.width, self.height, ppi);
        if !super::bitmap_fits(w, h) {
            return Err(Failure::limit(
                "PNG 太大，请缩小画板、降低分辨率或改用矢量格式",
            ));
        }
        let data = Output::new()?;
        let format = Owned::string("public.png")?;
        let dpi = Owned::number(ppi as i64)?;
        let ppm = Owned::number((ppi as f64 / 0.0254).round() as i64)?;
        // SAFETY: Quartz allocates the checked width × height RGBA surface.
        // ImageIO owns the image during encoding, and all retained CF objects
        // are alive until the destination has been finalized.
        unsafe {
            let space = Owned::take(CGColorSpaceCreateWithName(kCGColorSpaceSRGB))?;
            const PREMULTIPLIED_LAST: u32 = 1;
            let context = Owned::take(CGBitmapContextCreate(
                null_mut(),
                w,
                h,
                8,
                w * 4,
                space.ptr(),
                PREMULTIPLIED_LAST,
            ))
            .map_err(|_| Failure::new("无法分配 PNG 绘图缓冲区", "EXPORT_FAILED"))?;
            self.draw(context.ptr(), w as f64, h as f64, self.transparent);
            let image = Owned::take(CGBitmapContextCreateImage(context.ptr()))?;
            let destination = Owned::take(CGImageDestinationCreateWithData(
                data.ptr(),
                format.ptr(),
                1,
                null(),
            ))
            .map_err(|_| Failure::new("无法创建 PNG 图像", "EXPORT_FAILED"))?;
            let png = Owned::dict([
                (kCGImagePropertyPNGXPixelsPerMeter, ppm.ptr()),
                (kCGImagePropertyPNGYPixelsPerMeter, ppm.ptr()),
            ])?;
            let attrs = Owned::dict([
                (kCGImagePropertyDPIWidth, dpi.ptr()),
                (kCGImagePropertyDPIHeight, dpi.ptr()),
                (kCGImagePropertyPNGDictionary, png.ptr()),
            ])?;
            CGImageDestinationAddImage(destination.ptr(), image.ptr(), attrs.ptr());
            if !CGImageDestinationFinalize(destination.ptr()) {
                return Err(Failure::new("PNG 编码失败", "EXPORT_FAILED"));
            }
        }
        verify_png(&data, w, h, ppi)?;
        data.bytes()
    }
}

fn verify_png(data: &Output, w: usize, h: usize, ppi: u64) -> Result<()> {
    let invalid = || Failure::new("PNG 像素尺寸或分辨率校验未通过", "EXPORT_INVALID");
    // SAFETY: source and properties borrow only our newly finalized output.
    // Type IDs are checked before dereferencing each CFNumber.
    unsafe {
        let source =
            Owned::take(CGImageSourceCreateWithData(data.ptr(), null())).map_err(|_| invalid())?;
        let dict = Owned::take(CGImageSourceCopyPropertiesAtIndex(source.ptr(), 0, null()))
            .map_err(|_| invalid())?;
        let property = |key: Ref| -> Result<f64> {
            let raw = CFDictionaryGetValue(dict.ptr().cast(), key);
            let mut n = 0.0;
            if raw.is_null()
                || CFGetTypeID(raw) != CFNumberGetTypeID()
                || !CFNumberGetValue(
                    raw.cast(),
                    kCFNumberFloat64Type,
                    (&mut n as *mut f64).cast(),
                )
            {
                return Err(invalid());
            }
            Ok(n)
        };
        if property(kCGImagePropertyPixelWidth)? != w as f64
            || property(kCGImagePropertyPixelHeight)? != h as f64
            || (property(kCGImagePropertyDPIWidth)? - ppi as f64).abs() >= 0.1
            || (property(kCGImagePropertyDPIHeight)? - ppi as f64).abs() >= 0.1
        {
            return Err(invalid());
        }
    }
    Ok(())
}
fn verify_pdf(data: &Output, frame: Rect, photos: bool) -> Result<FontReport> {
    let invalid = || Failure::new("PDF 页数或结构校验未通过", "EXPORT_INVALID");
    // SAFETY: PDF pages and dictionaries are borrowed from the retained
    // document, and checked before traversal. No external PDF is opened.
    unsafe {
        let source = Owned::take(CGDataProviderCreateWithCFData(data.ptr()))?;
        let doc =
            Owned::take(CGPDFDocumentCreateWithProvider(source.ptr())).map_err(|_| invalid())?;
        if CGPDFDocumentGetNumberOfPages(doc.ptr()) != 1 {
            return Err(invalid());
        }
        let page = CGPDFDocumentGetPage(doc.ptr(), 1);
        if page.is_null() {
            return Err(invalid());
        }
        let measured = CGPDFPageGetBoxRect(page, 0);
        if (measured.w - frame.w).abs() >= 0.1 * PT_PER_MM
            || (measured.h - frame.h).abs() >= 0.1 * PT_PER_MM
        {
            return Err(Failure::new(
                "PDF 页框误差达到 0.1 mm，请检查画板尺寸",
                "EXPORT_INVALID",
            ));
        }
        let embedded = contains_image(CGPDFPageGetDictionary(page), 0);
        if photos && !embedded {
            return Err(Failure::new("PDF 未能保留照片", "EXPORT_INVALID"));
        }
        if embedded && !photos {
            return Err(Failure::new(
                "PDF 包含位图，请检查彩色字形",
                "PDF_RASTERIZED",
            ));
        }
        let mut report = FontReport::default();
        let mut resources = null();
        let mut fonts = null();
        if CGPDFDictionaryGetDictionary(
            CGPDFPageGetDictionary(page),
            c"Resources".as_ptr(),
            &mut resources,
        ) && !resources.is_null()
            && CGPDFDictionaryGetDictionary(resources, c"Font".as_ptr(), &mut fonts)
            && !fonts.is_null()
        {
            CGPDFDictionaryApplyFunction(
                fonts,
                inspect_font,
                (&mut report as *mut FontReport).cast(),
            );
        }
        Ok(report)
    }
}

#[derive(Default)]
pub(super) struct FontReport {
    pub total: usize,
    pub embedded: usize,
}

// Only Quartz output for the page drawn above is inspected. All dictionary
// and stream pointers belong to the retained PDF document during this call.
unsafe fn has_font_file(font: Ref) -> bool {
    let mut desc = null();
    if font.is_null()
        || !CGPDFDictionaryGetDictionary(font, c"FontDescriptor".as_ptr(), &mut desc)
        || desc.is_null()
    {
        return false;
    }
    [c"FontFile", c"FontFile2", c"FontFile3"].iter().any(|key| {
        let mut stream = null();
        CGPDFDictionaryGetStream(desc, key.as_ptr(), &mut stream) && !stream.is_null()
    })
}

// Type 0 fonts reference CID fonts via DescendantFonts. Each descendant
// needs its own font program. A subset prefix alone is insufficient.
unsafe extern "C" fn inspect_font(_: *const c_char, object: Ref, info: *mut c_void) {
    const DICTIONARY: i32 = 8;
    let count = &mut *info.cast::<FontReport>();
    count.total += 1;
    let mut font: Ref = null();
    if !CGPDFObjectGetValue(object, DICTIONARY, (&mut font as *mut Ref).cast()) || font.is_null() {
        return;
    }
    let mut children = null();
    let embedded = if CGPDFDictionaryGetArray(font, c"DescendantFonts".as_ptr(), &mut children)
        && !children.is_null()
    {
        let n = CGPDFArrayGetCount(children);
        n > 0
            && (0..n).all(|i| {
                let mut child = null();
                CGPDFArrayGetDictionary(children, i, &mut child) && has_font_file(child)
            })
    } else {
        has_font_file(font)
    };
    if embedded {
        count.embedded += 1;
    }
}

struct Scan {
    depth: u8,
    found: bool,
}
// SAFETY: CGPDFDictionaryApplyFunction invokes us synchronously with a
// borrowed object and the stack-allocated Scan for this recursion level.
unsafe extern "C" fn visit(_: *const c_char, object: Ref, info: *mut c_void) {
    const STREAM: i32 = 9;
    let scan = &mut *info.cast::<Scan>();
    let mut stream: Ref = null();
    if scan.found
        || !CGPDFObjectGetValue(object, STREAM, (&mut stream as *mut Ref).cast())
        || stream.is_null()
    {
        return;
    }
    let dict = CGPDFStreamGetDictionary(stream);
    let mut name = null();
    if !dict.is_null()
        && CGPDFDictionaryGetName(dict, c"Subtype".as_ptr(), &mut name)
        && !name.is_null()
    {
        scan.found = match CStr::from_ptr(name).to_bytes() {
            b"Image" => true,
            b"Form" => contains_image(dict, scan.depth + 1),
            _ => false,
        }
    }
}
// SAFETY: parent is a borrowed page or form dictionary in the live document.
unsafe fn contains_image(parent: Ref, depth: u8) -> bool {
    if depth >= 8 {
        return true;
    }
    let mut resources = null();
    let mut objects = null();
    if parent.is_null()
        || !CGPDFDictionaryGetDictionary(parent, c"Resources".as_ptr(), &mut resources)
        || resources.is_null()
        || !CGPDFDictionaryGetDictionary(resources, c"XObject".as_ptr(), &mut objects)
        || objects.is_null()
    {
        return false;
    }
    let mut scan = Scan {
        depth,
        found: false,
    };
    CGPDFDictionaryApplyFunction(objects, visit, (&mut scan as *mut Scan).cast());
    scan.found
}

#[cfg(feature = "palette-audit")]
impl Scene {
    pub(super) fn contrast(&self) -> Result<(u8, f64)> {
        // Preserve the original census's 152 px longest edge, uniform scale
        // and upper-left origin. The fractional outside margin stays white.
        let scale = 152. / self.width.max(self.height);
        let width = self.width * scale;
        let height = self.height * scale;
        let w = width.ceil() as usize;
        let h = height.ceil() as usize;
        let mut rgba = vec![255_u8; w * h * 4];
        // SAFETY: Scene dimensions are positive and bounded. The context
        // borrows all 4*w*h bytes exclusively until its drop at block end.
        unsafe {
            let space = Owned::take(CGColorSpaceCreateWithName(kCGColorSpaceSRGB))?;
            const BIG_ENDIAN_RGBA: u32 = (4 << 12) | 1;
            let context = Owned::take(CGBitmapContextCreate(
                rgba.as_mut_ptr().cast(),
                w,
                h,
                8,
                w * 4,
                space.ptr(),
                BIG_ENDIAN_RGBA,
            ))?;
            CGContextTranslateCTM(context.ptr(), 0., h as f64 - height);
            self.draw(context.ptr(), width, height, false);
        }
        let (mut peak, mut ink) = (0, 0_u32);
        for &[r, g, b, _] in rgba.as_chunks::<4>().0 {
            let contrast = 255 - r.min(g).min(b);
            peak = peak.max(contrast);
            ink += u32::from(contrast);
        }
        Ok((peak, f64::from(ink) / 255.))
    }
}

/// A transient, bounded sRGB surface for the local eyedropper. No screen,
/// WebView pixels, grid, handles or other windows participate.
pub struct Colors {
    pixels: Vec<u8>,
    size: [usize; 2],
    board: [f64; 2],
}
impl Colors {
    pub fn render(scene: &serde_json::Value) -> std::result::Result<Self, String> {
        Scene::new(scene)
            .and_then(Self::raster)
            .map_err(|e| e.describe())
    }
    fn raster(scene: Scene) -> Result<Self> {
        let zoom = (2048. / scene.width.max(scene.height)).min(25.);
        let (w, h) = (
            (scene.width * zoom).ceil() as usize,
            (scene.height * zoom).ceil() as usize,
        );
        let mut pixels = vec![0u8; w * h * 4];
        // SAFETY: the buffer outlives the context, whose dimensions are
        // limited by the board aspect ratio and a 2048px longest edge.
        unsafe {
            let space = Owned::take(CGColorSpaceCreateWithName(kCGColorSpaceSRGB))?;
            let context = Owned::take(CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                w,
                h,
                8,
                w * 4,
                space.ptr(),
                1,
            ))?;
            scene.draw(context.ptr(), w as f64, h as f64, false);
        }
        Ok(Self {
            pixels,
            size: [w, h],
            board: [scene.width, scene.height],
        })
    }
    pub fn sample(&self, point: [f64; 2]) -> Option<String> {
        let mut xy = [0; 2];
        for (i, p) in point.into_iter().enumerate() {
            if !(0.0..=self.board[i]).contains(&p) {
                return None;
            }
            xy[i] = ((p / self.board[i] * self.size[i] as f64) as usize).min(self.size[i] - 1);
        }
        let i = 4 * (xy[1] * self.size[0] + xy[0]);
        let c = &self.pixels[i..i + 3];
        Some(format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]))
    }
}

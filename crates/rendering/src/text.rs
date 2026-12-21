//! Text uses the measured CTLine itself at draw time. No browser font metrics
//! or bitmap fallback enters a document or a vector export.
use crate::{bounds::Rect, coord, flag, number, Budget, Failure, Result};
#[cfg(target_os = "macos")]
use crate::{ffi::*, PT_PER_MM};
#[cfg(target_os = "macos")]
use core_foundation_sys::{
    array::{kCFTypeArrayCallBacks, CFArrayCreate, CFArrayGetCount, CFArrayGetValueAtIndex},
    attributed_string::CFAttributedStringCreate,
    base::CFRange,
    dictionary::CFDictionaryGetValue,
    number::kCFBooleanTrue,
    string::{
        kCFStringEncodingUTF8, CFStringGetCString, CFStringGetLength,
        CFStringGetMaximumSizeForEncoding,
    },
};
use serde_json::Value;
#[cfg(target_os = "macos")]
use std::ptr::{null, null_mut};

pub struct Label {
    pub value: String,
    pub anchor: String,
    pub italic: bool,
    pub weight: u16,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub bounds: Rect,
    #[cfg(target_os = "macos")]
    origin: f64,
    #[cfg(target_os = "macos")]
    line: Owned,
}

#[cfg(target_os = "macos")]
fn prepare(value: &str, weight: u16, italic: bool, size: f64) -> Result<Owned> {
    let (face, han) = match weight {
        600 | 700 => ("Bold", "PingFangSC-Semibold"),
        500 => ("Medium", "PingFangSC-Medium"),
        _ => ("", "PingFangSC-Regular"),
    };
    let suffix = if italic { "Italic" } else { "" };
    let hyphen = if italic || !face.is_empty() { "-" } else { "" };
    let latin = Owned::string(&format!("HelveticaNeue{hyphen}{face}{suffix}"))?;
    let han = Owned::string(han)?;
    let content = Owned::string(value)?;
    // SAFETY: CF containers retain their elements. The attributed string and
    // CTLine each retain all resources they need before local handles drop.
    unsafe {
        let fallback = Owned::take(CTFontDescriptorCreateWithNameAndSize(han.ptr(), 0.))?;
        let cascade =
            Owned::take(CFArrayCreate(null(), &fallback.ptr(), 1, &kCFTypeArrayCallBacks).cast())?;
        let attrs = Owned::dict([
            (kCTFontNameAttribute, latin.ptr()),
            (kCTFontCascadeListAttribute, cascade.ptr()),
        ])?;
        let descriptor = Owned::take(CTFontDescriptorCreateWithAttributes(attrs.ptr()))?;
        let font = Owned::take(CTFontCreateWithFontDescriptor(
            descriptor.ptr(),
            size * PT_PER_MM,
            null(),
        ))?;
        let attrs = Owned::dict([
            (kCTFontAttributeName, font.ptr()),
            (
                kCTForegroundColorFromContextAttributeName,
                kCFBooleanTrue.cast(),
            ),
        ])?;
        let attributed = Owned::take(
            CFAttributedStringCreate(null(), content.ptr().cast(), attrs.ptr().cast()).cast(),
        )?;
        let line = Owned::take(CTLineCreateWithAttributedString(attributed.ptr()))?;
        verify_glyphs(line.ptr())?;
        Ok(line)
    }
}

// SAFETY: line must be a live CTLineRef. Each run and font is borrowed from it.
#[cfg(target_os = "macos")]
unsafe fn verify_glyphs(line: Ref) -> Result<()> {
    let unknown = || Failure::new("本机没有能显示此字符的字体，请检查符号", "FONT_UNAVAILABLE");
    let runs = CTLineGetGlyphRuns(line);
    if runs.is_null() {
        return Err(unknown());
    }
    for i in 0..CFArrayGetCount(runs.cast()) {
        let run = CFArrayGetValueAtIndex(runs.cast(), i);
        let count = CTRunGetGlyphCount(run);
        if count <= 0 {
            continue;
        }
        let actual = CFDictionaryGetValue(CTRunGetAttributes(run).cast(), kCTFontAttributeName);
        if actual.is_null() {
            return Err(unknown());
        }
        let name = Owned::take(CTFontCopyPostScriptName(actual))?;
        let size = CFStringGetMaximumSizeForEncoding(
            CFStringGetLength(name.ptr().cast()),
            kCFStringEncodingUTF8,
        );
        if !(0..=65536).contains(&size) {
            return Err(unknown());
        }
        let mut bytes = vec![0u8; size as usize + 1];
        if CFStringGetCString(
            name.ptr().cast(),
            bytes.as_mut_ptr().cast(),
            bytes.len() as isize,
            kCFStringEncodingUTF8,
        ) == 0
            || bytes
                .windows(10)
                .any(|s| s.eq_ignore_ascii_case(b"lastresort"))
        {
            return Err(unknown());
        }
        const COLOR_GLYPHS: u32 = 1 << 13;
        if CTFontGetSymbolicTraits(actual) & COLOR_GLYPHS != 0 {
            return Err(Failure::new(
                "彩色字形可能在 PDF 中栅格化，请改用单色符号",
                "COLOR_GLYPH",
            ));
        }
        let mut glyphs = vec![0u16; count as usize];
        CTRunGetGlyphs(
            run,
            CFRange {
                location: 0,
                length: count,
            },
            glyphs.as_mut_ptr(),
        );
        if glyphs.contains(&0) {
            return Err(Failure::new(
                "文字包含本机字体缺少的字形，请检查符号",
                "FONT_UNAVAILABLE",
            ));
        }
    }
    Ok(())
}

impl Label {
    pub fn parse(fields: &Value, budget: &mut Budget) -> Result<Self> {
        let x = coord(fields, "x")?;
        let y = coord(fields, "y")?;
        let size = number(&fields["size"], "size", 0.05, 250.)?;
        let weight = fields
            .get("weight")
            .map(|n| number(n, "weight", -10_000., 10_000.))
            .transpose()?
            .unwrap_or(400.);
        if ![400., 500., 600., 700.].contains(&weight) {
            return Err(Failure::invalid("文字字重不受支持"));
        }
        let weight = weight as u16;
        let italic = flag(fields, "italic")?;
        let anchor = match fields.get("anchor") {
            None => "start",
            Some(v) => v
                .as_str()
                .filter(|s| matches!(*s, "start" | "middle" | "end"))
                .ok_or_else(|| Failure::invalid("文字对齐方式无效"))?,
        };
        let value = fields["text"]
            .as_str()
            .filter(|v| {
                v.len() <= 16_384
                    && v.chars()
                        .all(|c| c >= ' ' && !matches!(c, '\u{fffe}' | '\u{ffff}'))
            })
            .ok_or_else(|| Failure::new("文字必须是单行有效字符串，最长 16 KiB", "INVALID_TEXT"))?;
        if value.len() > budget.text_bytes {
            return Err(Failure::limit("画板文字超出 1 MiB"));
        }
        budget.text_bytes -= value.len();
        #[cfg(windows)]
        // Filled from the same laid-out glyphs used by the PDF and PNG exporters.
        let bounds = Rect::new(x, y, 0., 0.);
        #[cfg(target_os = "macos")]
        let (line, origin, bounds) = {
            let line = prepare(value, weight, italic, size)?;
            const USE_GLYPH_PATH_BOUNDS: usize = 1 << 3;
            // SAFETY: getters borrow the live line and accept NULL for unused metrics.
            let (advance, ink) = unsafe {
                (
                    CTLineGetTypographicBounds(line.ptr(), null_mut(), null_mut(), null_mut())
                        / PT_PER_MM,
                    CTLineGetBoundsWithOptions(line.ptr(), USE_GLYPH_PATH_BOUNDS),
                )
            };
            let origin = x - match anchor {
                "middle" => advance / 2.,
                "end" => advance,
                _ => 0.,
            };
            let bounds = if ink.w <= 0. || ink.h <= 0. || !ink.origin.x.is_finite() {
                Rect::new(origin, y, advance, 0.)
            } else {
                Rect::new(
                    origin + ink.origin.x / PT_PER_MM,
                    y - (ink.origin.y + ink.h) / PT_PER_MM,
                    ink.w / PT_PER_MM,
                    ink.h / PT_PER_MM,
                )
            };
            (line, origin, bounds)
        };
        Ok(Self {
            value: value.into(),
            anchor: anchor.into(),
            italic,
            weight,
            x,
            y,
            size,
            bounds,
            #[cfg(target_os = "macos")]
            origin,
            #[cfg(target_os = "macos")]
            line,
        })
    }

    /// SAFETY: c is a live Quartz drawing context with a top-down mm CTM.
    #[cfg(target_os = "macos")]
    pub unsafe fn draw(&self, c: Ref, height: f64) {
        // Absolute page positions preserve the logical order of /ActualText.
        CGContextTranslateCTM(c, 0., height);
        CGContextScaleCTM(c, 1. / PT_PER_MM, -1. / PT_PER_MM);
        CGContextSetTextMatrix(
            c,
            Transform {
                a: 1.,
                b: 0.,
                c: 0.,
                d: 1.,
                tx: 0.,
                ty: 0.,
            },
        );
        CGContextSetTextPosition(c, self.origin * PT_PER_MM, (height - self.y) * PT_PER_MM);
        CTLineDraw(self.line.ptr(), c);
    }
}

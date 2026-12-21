//! Small macOS ABI surface. All graphics objects created here are CF types.
//! Borrowed Get results must never enter Owned. Core Foundation containers
//! retain keys and values; a prepared CTLine owns its runs and fallback fonts.
use crate::{Failure, Result};
use core_foundation_sys::{
    base::{CFRange, CFRelease, CFTypeRef},
    data::{CFDataCreateMutable, CFDataGetBytePtr, CFDataGetLength},
    dictionary::{
        kCFTypeDictionaryKeyCallBacks, kCFTypeDictionaryValueCallBacks, CFDictionaryCreate,
    },
    number::{kCFNumberSInt64Type, CFNumberCreate},
    string::{kCFStringEncodingUTF8, CFStringCreateWithBytes},
};
use std::{
    ffi::{c_char, c_void},
    ptr::null,
};
pub type Ref = CFTypeRef;

pub struct Owned(Ref);
impl Owned {
    /// SAFETY: pass a +1 CF object returned by a Create or Copy function.
    pub unsafe fn take(ptr: Ref) -> Result<Self> {
        if ptr.is_null() {
            Err(Failure::new("无法创建原生绘图资源", "EXPORT_FAILED"))
        } else {
            Ok(Self(ptr))
        }
    }
    pub fn ptr(&self) -> Ref {
        self.0
    }

    pub fn string(value: &str) -> Result<Self> {
        // SAFETY: CFString copies the given UTF-8 bytes (no NUL termination).
        unsafe {
            Self::take(
                CFStringCreateWithBytes(
                    null(),
                    value.as_ptr(),
                    value.len() as isize,
                    kCFStringEncodingUTF8,
                    0,
                )
                .cast(),
            )
        }
    }

    pub fn number(value: i64) -> Result<Self> {
        // SAFETY: CFNumber copies the supplied i64 synchronously.
        unsafe {
            Self::take(
                CFNumberCreate(null(), kCFNumberSInt64Type, (&value as *const i64).cast()).cast(),
            )
        }
    }

    /// SAFETY: every key and value must point to a live CF object.
    pub unsafe fn dict<const N: usize>(items: [(Ref, Ref); N]) -> Result<Self> {
        let keys = items.map(|(k, _)| k);
        let values = items.map(|(_, v)| v);
        Self::take(
            CFDictionaryCreate(
                null(),
                keys.as_ptr(),
                values.as_ptr(),
                N as isize,
                &kCFTypeDictionaryKeyCallBacks,
                &kCFTypeDictionaryValueCallBacks,
            )
            .cast(),
        )
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: only non-null owned Create/Copy results are admitted.
        unsafe { CFRelease(self.0) }
    }
}
pub struct Output(Owned);
impl Output {
    pub fn new() -> Result<Self> {
        // SAFETY: default allocator, unbounded growable buffer.
        unsafe { Ok(Self(Owned::take(CFDataCreateMutable(null(), 0).cast())?)) }
    }
    pub fn ptr(&self) -> Ref {
        self.0.ptr()
    }
    pub fn bytes(&self) -> Result<Vec<u8>> {
        // SAFETY: the destination is finalized before copying. The CFData
        // object is kept alive and its bytes are never exposed or mutated.
        unsafe {
            let len = CFDataGetLength(self.ptr().cast());
            let src = CFDataGetBytePtr(self.ptr().cast());
            if len <= 0 || src.is_null() {
                return Err(Failure::new("导出文件内容为空", "EXPORT_INVALID"));
            }
            Ok(std::slice::from_raw_parts(src, len as usize).to_vec())
        }
    }
}

#[repr(C)]
#[derive(Default, Clone, Copy, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}
#[repr(C)]
#[derive(Default, Clone, Copy, Debug)]
pub struct Rect {
    pub origin: Point,
    pub w: f64,
    pub h: f64,
}
impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self {
            origin: Point { x, y },
            w,
            h,
        }
    }
    pub fn expand(self, r: f64) -> Self {
        Self::new(
            self.origin.x - r,
            self.origin.y - r,
            self.w + 2. * r,
            self.h + 2. * r,
        )
    }
    pub fn overflow(self, width: f64, height: f64) -> f64 {
        (-self.origin.x)
            .max(-self.origin.y)
            .max(self.origin.x + self.w - width)
            .max(self.origin.y + self.h - height)
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Transform {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

#[link(name = "CoreText", kind = "framework")]
extern "C" {
    pub static kCTFontNameAttribute: Ref;
    pub static kCTFontCascadeListAttribute: Ref;
    pub static kCTFontAttributeName: Ref;
    pub static kCTForegroundColorFromContextAttributeName: Ref;
    pub fn CTFontDescriptorCreateWithNameAndSize(name: Ref, size: f64) -> Ref;
    pub fn CTFontDescriptorCreateWithAttributes(attributes: Ref) -> Ref;
    pub fn CTFontCreateWithFontDescriptor(
        descriptor: Ref,
        size: f64,
        matrix: *const Transform,
    ) -> Ref;
    pub fn CTFontCopyPostScriptName(font: Ref) -> Ref;
    pub fn CTFontGetSymbolicTraits(font: Ref) -> u32;
    pub fn CTLineCreateWithAttributedString(string: Ref) -> Ref;
    pub fn CTLineGetGlyphRuns(line: Ref) -> Ref;
    pub fn CTRunGetGlyphCount(run: Ref) -> isize;
    pub fn CTRunGetAttributes(run: Ref) -> Ref;
    pub fn CTRunGetGlyphs(run: Ref, range: CFRange, buffer: *mut u16);
    pub fn CTLineGetTypographicBounds(
        line: Ref,
        ascent: *mut f64,
        descent: *mut f64,
        leading: *mut f64,
    ) -> f64;
    pub fn CTLineGetBoundsWithOptions(line: Ref, options: usize) -> Rect;
    pub fn CTLineDraw(line: Ref, c: Ref);
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    pub static kCGColorSpaceSRGB: Ref;
    pub static kCGPDFContextCreator: Ref;
    pub fn CGColorCreateSRGB(r: f64, g: f64, b: f64, a: f64) -> Ref;
    pub fn CGColorSpaceCreateWithName(name: Ref) -> Ref;
    pub fn CGPathCreateWithRect(rect: Rect, transform: *const Transform) -> Ref;
    pub fn CGPathCreateWithRoundedRect(
        rect: Rect,
        rx: f64,
        ry: f64,
        transform: *const Transform,
    ) -> Ref;
    pub fn CGPathCreateWithEllipseInRect(rect: Rect, transform: *const Transform) -> Ref;
    pub fn CGPathCreateMutable() -> Ref;
    pub fn CGPathMoveToPoint(path: Ref, transform: *const Transform, x: f64, y: f64);
    pub fn CGPathAddLineToPoint(path: Ref, transform: *const Transform, x: f64, y: f64);
    pub fn CGPathAddQuadCurveToPoint(
        path: Ref,
        transform: *const Transform,
        cx: f64,
        cy: f64,
        x: f64,
        y: f64,
    );
    pub fn CGPathAddCurveToPoint(
        path: Ref,
        transform: *const Transform,
        c1x: f64,
        c1y: f64,
        c2x: f64,
        c2y: f64,
        x: f64,
        y: f64,
    );
    pub fn CGPathCloseSubpath(path: Ref);
    pub fn CGPathGetCurrentPoint(path: Ref) -> Point;
    pub fn CGPathGetPathBoundingBox(path: Ref) -> Rect;
    pub fn CGPathCreateCopyByTransformingPath(path: Ref, matrix: *const Transform) -> Ref;
    pub fn CGGradientCreateWithColorComponents(
        space: Ref,
        components: *const f64,
        locations: *const f64,
        count: usize,
    ) -> Ref;
    pub fn CGContextSetAlpha(c: Ref, alpha: f64);
    pub fn CGContextClip(c: Ref);
    pub fn CGContextDrawLinearGradient(
        c: Ref,
        gradient: Ref,
        start: Point,
        end: Point,
        options: u32,
    );
    pub fn CGContextBeginTransparencyLayerWithRect(c: Ref, rect: Rect, options: Ref);
    pub fn CGContextEndTransparencyLayer(c: Ref);
    pub fn CGContextSaveGState(c: Ref);
    pub fn CGContextRestoreGState(c: Ref);
    pub fn CGContextSetFillColorWithColor(c: Ref, color: Ref);
    pub fn CGContextSetGrayFillColor(c: Ref, gray: f64, alpha: f64);
    pub fn CGContextSetStrokeColorWithColor(c: Ref, color: Ref);
    pub fn CGContextSetLineWidth(c: Ref, width: f64);
    pub fn CGContextSetLineDash(c: Ref, phase: f64, lengths: *const f64, count: usize);
    pub fn CGContextSetLineJoin(c: Ref, join: i32);
    pub fn CGContextSetLineCap(c: Ref, cap: i32);
    pub fn CGContextSetShouldAntialias(c: Ref, enabled: bool);
    pub fn CGContextTranslateCTM(c: Ref, x: f64, y: f64);
    pub fn CGContextScaleCTM(c: Ref, x: f64, y: f64);
    pub fn CGContextSetTextMatrix(c: Ref, matrix: Transform);
    pub fn CGContextSetTextPosition(c: Ref, x: f64, y: f64);
    pub fn CGContextClipToRect(c: Ref, rect: Rect);
    pub fn CGContextClearRect(c: Ref, rect: Rect);
    pub fn CGContextFillRect(c: Ref, rect: Rect);
    pub fn CGContextAddPath(c: Ref, path: Ref);
    pub fn CGContextDrawPath(c: Ref, mode: i32);

    pub fn CGDataConsumerCreateWithCFData(data: Ref) -> Ref;
    pub fn CGPDFContextCreate(consumer: Ref, box_rect: *const Rect, aux: Ref) -> Ref;
    pub fn CGPDFContextBeginPage(c: Ref, info: Ref);
    pub fn CGPDFContextEndPage(c: Ref);
    pub fn CGPDFContextClose(c: Ref);
    pub fn CGDataProviderCreateWithCFData(data: Ref) -> Ref;
    pub fn CGPDFDocumentCreateWithProvider(provider: Ref) -> Ref;
    pub fn CGPDFDocumentGetNumberOfPages(doc: Ref) -> usize;
    pub fn CGPDFDocumentGetPage(doc: Ref, n: usize) -> Ref;
    pub fn CGPDFPageGetBoxRect(page: Ref, kind: i32) -> Rect;
    pub fn CGPDFPageGetDictionary(page: Ref) -> Ref;
    pub fn CGPDFDictionaryGetDictionary(dict: Ref, key: *const c_char, value: *mut Ref) -> bool;
    pub fn CGPDFDictionaryGetStream(dict: Ref, key: *const c_char, value: *mut Ref) -> bool;
    pub fn CGPDFDictionaryGetArray(dict: Ref, key: *const c_char, value: *mut Ref) -> bool;
    pub fn CGPDFArrayGetCount(array: Ref) -> usize;
    pub fn CGPDFArrayGetDictionary(array: Ref, i: usize, value: *mut Ref) -> bool;
    pub fn CGPDFDictionaryGetName(dict: Ref, key: *const c_char, value: *mut *const c_char)
        -> bool;
    pub fn CGPDFDictionaryApplyFunction(
        dict: Ref,
        callback: unsafe extern "C" fn(*const c_char, Ref, *mut c_void),
        info: *mut c_void,
    );
    pub fn CGPDFObjectGetValue(object: Ref, kind: i32, value: *mut c_void) -> bool;
    pub fn CGPDFStreamGetDictionary(stream: Ref) -> Ref;
    pub fn CGBitmapContextCreate(
        data: *mut c_void,
        w: usize,
        h: usize,
        bits: usize,
        stride: usize,
        space: Ref,
        options: u32,
    ) -> Ref;
    pub fn CGBitmapContextCreateImage(c: Ref) -> Ref;
    pub fn CGImageGetWidth(image: Ref) -> usize;
    pub fn CGImageGetHeight(image: Ref) -> usize;
    pub fn CGImageCreateWithImageInRect(image: Ref, rect: Rect) -> Ref;
    pub fn CGContextDrawImage(c: Ref, rect: Rect, image: Ref);
    pub fn CGContextConcatCTM(c: Ref, transform: Transform);
    pub fn CGContextDrawPDFPage(c: Ref, page: Ref);
    pub fn CGPDFDocumentIsUnlocked(doc: Ref) -> bool;
    pub fn CGPDFPageGetRotationAngle(page: Ref) -> i32;
    pub fn CGPDFPageGetDrawingTransform(
        page: Ref,
        kind: i32,
        rect: Rect,
        rotation: i32,
        preserve: bool,
    ) -> Transform;
}
#[link(name = "ImageIO", kind = "framework")]
extern "C" {
    pub static kCGImagePropertyDPIWidth: Ref;
    pub static kCGImagePropertyDPIHeight: Ref;
    pub static kCGImagePropertyPNGDictionary: Ref;
    pub static kCGImagePropertyPNGXPixelsPerMeter: Ref;
    pub static kCGImagePropertyPNGYPixelsPerMeter: Ref;
    pub static kCGImagePropertyOrientation: Ref;
    pub static kCGImageSourceCreateThumbnailFromImageAlways: Ref;
    pub static kCGImageSourceCreateThumbnailWithTransform: Ref;
    pub static kCGImageSourceThumbnailMaxPixelSize: Ref;
    pub static kCGImageSourceShouldCache: Ref;
    pub static kCGImageDestinationLossyCompressionQuality: Ref;
    pub fn CGImageSourceCreateImageAtIndex(source: Ref, index: usize, options: Ref) -> Ref;
    pub fn CGImageSourceCreateThumbnailAtIndex(source: Ref, index: usize, options: Ref) -> Ref;
    pub fn CGImageSourceGetCount(source: Ref) -> usize;
    pub static kCGImagePropertyPixelWidth: Ref;
    pub static kCGImagePropertyPixelHeight: Ref;
    pub fn CGImageDestinationCreateWithData(
        data: Ref,
        format: Ref,
        count: usize,
        options: Ref,
    ) -> Ref;
    pub fn CGImageDestinationAddImage(destination: Ref, image: Ref, props: Ref);
    pub fn CGImageDestinationFinalize(destination: Ref) -> bool;
    pub fn CGImageSourceCreateWithData(data: Ref, options: Ref) -> Ref;
    pub fn CGImageSourceCopyPropertiesAtIndex(source: Ref, index: usize, options: Ref) -> Ref;
}

#[repr(C)]
pub struct PathElement {
    pub kind: i32,
    pub points: *const Point,
}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    pub fn CGPathApply(
        path: Ref,
        info: *mut c_void,
        callback: unsafe extern "C" fn(*mut c_void, *const PathElement),
    );
}

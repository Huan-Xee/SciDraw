//! Only paths created here can reach the Quartz drawing APIs.
use crate::{ffi::*, svg::num, Result};
use std::{ffi::c_void, ptr::null};
pub type Color = Owned;
pub fn color(s: &str) -> Result<Color> {
    let rgb = u32::from_str_radix(&s[1..], 16).map_err(|_| crate::Failure::invalid("颜色无效"))?;
    let c = |shift: u32| ((rgb >> shift) & 255) as f64 / 255.;
    // SAFETY: components are bounded and CGColorCreateSRGB returns +1.
    unsafe { Owned::take(CGColorCreateSRGB(c(16), c(8), c(0), 1.)) }
}
pub fn gradient(first: &str, second: &str) -> Result<Color> {
    let rgb = |ink: &str| {
        [1, 3, 5].map(|i| u8::from_str_radix(&ink[i..i + 2], 16).unwrap() as f64 / 255.)
    };
    let [r, g, b] = rgb(first);
    let [u, v, w] = rgb(second);
    let components = [r, g, b, 1., u, v, w, 1.];
    // SAFETY: two sRGB+alpha stops are passed by value. Core Graphics
    // copies all eight components. Null locations mean equal spacing.
    unsafe {
        let space = Owned::take(CGColorSpaceCreateWithName(kCGColorSpaceSRGB))?;
        Owned::take(CGGradientCreateWithColorComponents(
            space.ptr(),
            components.as_ptr(),
            null(),
            2,
        ))
    }
}
pub struct NativePath(Owned);
impl NativePath {
    pub fn ptr(&self) -> Ref {
        self.0.ptr()
    }
    pub fn ellipse(frame: Rect) -> Result<Self> {
        // SAFETY: validated positive, finite frame; no transform.
        unsafe { Owned::take(CGPathCreateWithEllipseInRect(frame, null())).map(Self) }
    }
    pub fn rect(frame: Rect, rx: f64, ry: f64) -> Result<Self> {
        // SAFETY: radii are clamped to half the corresponding dimension.
        unsafe {
            Owned::take(if rx == 0. {
                CGPathCreateWithRect(frame, null())
            } else {
                CGPathCreateWithRoundedRect(frame, rx, ry, null())
            })
            .map(Self)
        }
    }
    pub fn bounds(&self) -> Rect {
        // SAFETY: self owns a valid CGPathRef.
        unsafe { CGPathGetPathBoundingBox(self.ptr()) }
    }
    pub fn transformed_bounds(&self, m: &Transform) -> Result<Rect> {
        // SAFETY: the path and the affine transform live through the copy.
        unsafe {
            let copy = Owned::take(CGPathCreateCopyByTransformingPath(self.ptr(), m))?;
            Ok(CGPathGetPathBoundingBox(copy.ptr()))
        }
    }
    pub fn polyline(&self) -> String {
        let mut out = String::new();
        // SAFETY: synchronous traversal of a validated API-1 polyline.
        unsafe { CGPathApply(self.ptr(), (&mut out as *mut String).cast(), segment) };
        out
    }
    pub fn new() -> Result<Self> {
        // SAFETY: the parser mutates only a fresh CGMutablePath.
        unsafe { Owned::take(CGPathCreateMutable()).map(Self) }
    }
    // All points are validated by the parser. No user transforms.
    pub fn current(&self) -> Point {
        unsafe { CGPathGetCurrentPoint(self.ptr()) }
    }
    pub fn move_to(&mut self, q: Point) {
        unsafe { CGPathMoveToPoint(self.ptr(), null(), q.x, q.y) }
    }
    pub fn line_to(&mut self, q: Point) {
        unsafe { CGPathAddLineToPoint(self.ptr(), null(), q.x, q.y) }
    }
    pub fn quad_to(&mut self, a: Point, b: Point) {
        unsafe { CGPathAddQuadCurveToPoint(self.ptr(), null(), a.x, a.y, b.x, b.y) }
    }
    pub fn curve_to(&mut self, a: Point, b: Point, c: Point) {
        unsafe { CGPathAddCurveToPoint(self.ptr(), null(), a.x, a.y, b.x, b.y, c.x, c.y) }
    }
    pub fn close(&mut self) {
        unsafe { CGPathCloseSubpath(self.ptr()) }
    }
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

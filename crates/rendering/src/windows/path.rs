//! The shared parser emits SVG for painting. Measure exact Bézier extrema
//! in f64 here, before any conversion to screen or raster coordinates.
use crate::{
    bounds::{Point, Rect, Transform},
    svg::num,
    Result,
};
use kurbo::{Affine, BezPath, PathEl, Shape};
pub type Color = u32;
pub fn color(s: &str) -> Result<Color> {
    u32::from_str_radix(&s[1..], 16).map_err(|_| crate::Failure::invalid("颜色无效"))
}
#[derive(Default)]
pub struct NativePath {
    path: BezPath,
    frame: Option<(Rect, f64, f64)>,
    start: Point,
    current: Point,
}
impl NativePath {
    pub fn ellipse(frame: Rect) -> Result<Self> {
        Self::rect(frame, frame.w / 2., frame.h / 2.)
    }
    pub fn rect(frame: Rect, rx: f64, ry: f64) -> Result<Self> {
        Ok(Self {
            frame: Some((frame, rx, ry)),
            ..Self::default()
        })
    }
    pub fn bounds(&self) -> Rect {
        self.frame.map(|(r, _, _)| r).unwrap_or_else(|| {
            let b = self.path.bounding_box();
            Rect::new(b.x0, b.y0, b.width(), b.height())
        })
    }
    pub fn transformed_bounds(&self, m: &Transform) -> Result<Rect> {
        if let Some((r, rx, ry)) = self.frame {
            // A rounded rectangle is an inner rectangle plus an ellipse.
            // Project both onto each axis, including the exact ellipse extrema.
            let x = r.origin.x + r.w / 2.;
            let y = r.origin.y + r.h / 2.;
            let extent = |u: f64, v: f64| {
                (r.w / 2. - rx) * u.abs() + (r.h / 2. - ry) * v.abs() + (rx * u).hypot(ry * v)
            };
            let (dx, dy) = (extent(m.a, m.c), extent(m.b, m.d));
            return Ok(Rect::new(
                m.a * x + m.c * y + m.tx - dx,
                m.b * x + m.d * y + m.ty - dy,
                2. * dx,
                2. * dy,
            ));
        }
        let transform = Affine::new([m.a, m.b, m.c, m.d, m.tx, m.ty]);
        let b = (transform * &self.path).bounding_box();
        Ok(Rect::new(b.x0, b.y0, b.width(), b.height()))
    }
    pub fn polyline(&self) -> String {
        self.path
            .elements()
            .iter()
            .map(|e| match e {
                PathEl::MoveTo(q) => format!("M{} {}", num(q.x), num(q.y)),
                PathEl::LineTo(q) => format!("L{} {}", num(q.x), num(q.y)),
                PathEl::ClosePath => "Z".to_string(),
                _ => unreachable!("API-1 disallows curves"),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
    pub fn new() -> Result<Self> {
        Ok(Self::default())
    }
    pub fn current(&self) -> Point {
        self.current
    }
    pub fn move_to(&mut self, q: Point) {
        self.path.move_to((q.x, q.y));
        self.start = q;
        self.current = q;
    }
    pub fn line_to(&mut self, q: Point) {
        self.path.line_to((q.x, q.y));
        self.current = q;
    }
    pub fn quad_to(&mut self, a: Point, b: Point) {
        self.path.quad_to((a.x, a.y), (b.x, b.y));
        self.current = b;
    }
    pub fn curve_to(&mut self, a: Point, b: Point, c: Point) {
        self.path.curve_to((a.x, a.y), (b.x, b.y), (c.x, c.y));
        self.current = c;
    }
    pub fn close(&mut self) {
        self.path.close_path();
        self.current = self.start;
    }
}

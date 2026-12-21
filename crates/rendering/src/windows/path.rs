//! The shared parser emits SVG for painting. Measure exact Bézier extrema
//! in f64 here, before any conversion to screen or raster coordinates.
use crate::{
    bounds::{Point, Rect},
    svg::num,
    Result,
};
use kurbo::{BezPath, PathEl, Shape};
pub type Color = u32;
pub fn color(s: &str) -> Result<Color> {
    u32::from_str_radix(&s[1..], 16).map_err(|_| crate::Failure::invalid("颜色无效"))
}
#[derive(Default)]
pub struct NativePath {
    path: BezPath,
    frame: Option<Rect>,
    start: Point,
    current: Point,
}
impl NativePath {
    pub fn ellipse(frame: Rect) -> Result<Self> {
        Ok(Self {
            frame: Some(frame),
            ..Self::default()
        })
    }
    pub fn rect(frame: Rect, _: f64, _: f64) -> Result<Self> {
        Self::ellipse(frame)
    }
    pub fn bounds(&self) -> Rect {
        self.frame.unwrap_or_else(|| {
            let b = self.path.bounding_box();
            Rect::new(b.x0, b.y0, b.width(), b.height())
        })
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

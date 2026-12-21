//! Millimetre coordinates; also passed by value to Quartz on macOS.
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

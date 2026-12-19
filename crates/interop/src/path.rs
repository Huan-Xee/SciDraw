//! Normalize SVG commands before they reach the document. Every retained
//! coordinate pair is explicit, finite and expressed in local millimetres.
use crate::{g, json, Page, Res};
use std::f64::consts::FRAC_PI_2;
use std::fmt::Write;

pub type Point = [f64; 2];
#[derive(Clone, Copy)]
pub struct Affine(pub f64, pub f64, pub f64, pub f64, pub f64, pub f64);
impl Affine {
    pub const ID: Self = Self(1., 0., 0., 1., 0., 0.);
    pub fn translate(x: f64, y: f64) -> Self {
        Self(1., 0., 0., 1., x, y)
    }
    pub fn map(self, [x, y]: Point) -> Point {
        [
            self.0 * x + self.2 * y + self.4,
            self.1 * x + self.3 * y + self.5,
        ]
    }
    pub fn scale(self) -> f64 {
        (self.0 * self.3 - self.1 * self.2).abs().sqrt()
    }
    pub fn mul(self, b: Self) -> Self {
        let Self(a, c, d, e, _, _) = self;
        let [tx, ty] = self.map([b.4, b.5]);
        Self(
            a * b.0 + d * b.1,
            c * b.0 + e * b.1,
            a * b.2 + d * b.3,
            c * b.2 + e * b.3,
            tx,
            ty,
        )
    }
    pub fn parse(mut s: &str) -> Res<Self> {
        let mut current = Self::ID;
        for _ in 0..64 {
            s = s.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
            if s.is_empty() {
                return Ok(current);
            }
            let (name, rest) = s.split_once('(').ok_or("SVG 变换格式错误")?;
            let (args, rest) = rest.split_once(')').ok_or("SVG 变换未闭合")?;
            let a = numbers(args, 6)?;
            let op = match (name.trim(), a.as_slice()) {
                ("matrix", &[a, b, c, d, e, f]) => Self(a, b, c, d, e, f),
                ("translate", &[x]) => Self::translate(x, 0.),
                ("translate", &[x, y]) => Self::translate(x, y),
                ("scale", &[x]) => Self(x, 0., 0., x, 0., 0.),
                ("scale", &[x, y]) => Self(x, 0., 0., y, 0., 0.),
                ("rotate", &[angle]) | ("rotate", &[angle, _, _]) => {
                    let (s, c) = angle.to_radians().sin_cos();
                    let r = Self(c, s, -s, c, 0., 0.);
                    if a.len() == 3 {
                        Self::translate(a[1], a[2])
                            .mul(r)
                            .mul(Self::translate(-a[1], -a[2]))
                    } else {
                        r
                    }
                }
                ("skewX", &[angle]) => Self(1., 0., angle.to_radians().tan(), 1., 0., 0.),
                ("skewY", &[angle]) => Self(1., angle.to_radians().tan(), 0., 1., 0., 0.),
                _ => return Err("不支持的 SVG 变换参数".into()),
            };
            current = current.mul(op);
            s = rest;
        }
        Err("SVG 变换过多".into())
    }
}

struct Cursor<'s>(&'s str);
impl Cursor<'_> {
    fn peek(&mut self) -> Option<u8> {
        self.0 = self
            .0
            .trim_start_matches(|c: char| c == ',' || c.is_ascii_whitespace());
        self.0.as_bytes().first().copied()
    }
    fn one(&mut self) -> Res<u8> {
        let c = self.peek().filter(u8::is_ascii).ok_or("路径命令无效")?;
        self.0 = &self.0[1..];
        Ok(c)
    }
    fn flag(&mut self) -> Res<bool> {
        match self.one()? {
            b'0' => Ok(false),
            b'1' => Ok(true),
            _ => Err("椭圆弧标志应为 0 或 1".into()),
        }
    }
    fn number(&mut self) -> Res<f64> {
        self.peek();
        let b = self.0.as_bytes();
        let mut i = usize::from(matches!(b.first(), Some(b'+' | b'-')));
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if b.get(i) == Some(&b'.') {
            i += 1;
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
        }
        if matches!(b.get(i), Some(b'e' | b'E')) {
            i += 1;
            if matches!(b.get(i), Some(b'+' | b'-')) {
                i += 1;
            }
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
        }
        if i == 0 || i > 80 {
            return Err("SVG 路径缺少坐标或坐标无效".into());
        }
        let (v, rest) = self.0.split_at(i);
        self.0 = rest;
        crate::value(v, 0.)
    }
    fn pair(&mut self, base: Point) -> Res<Point> {
        Ok([base[0] + self.number()?, base[1] + self.number()?])
    }
}
pub fn numbers(s: &str, limit: usize) -> Res<Vec<f64>> {
    let mut cur = Cursor(s);
    let mut out = vec![];
    while cur.peek().is_some() {
        if out.len() >= limit {
            return Err("SVG 数组超过限制".into());
        }
        out.push(cur.number()?);
    }
    Ok(out)
}
#[derive(Default)]
pub struct Path {
    commands: Vec<char>,
    points: Vec<Point>,
}
impl Path {
    fn add(&mut self, cmd: char, pts: &[Point]) {
        self.commands.push(cmd);
        self.points.extend_from_slice(pts);
    }
    pub fn polygon(points: &[Point], closed: bool) -> Self {
        let mut path = Self::default();
        for (i, p) in points.iter().enumerate() {
            path.add(if i == 0 { 'M' } else { 'L' }, &[*p]);
        }
        if closed {
            path.add('Z', &[])
        }
        path
    }
    pub fn rounded([x, y, w, h]: [f64; 4], rx: f64, ry: f64) -> Self {
        let mut path = Self::default();
        let r = rx.min(w / 2.);
        let s = ry.min(h / 2.);
        let k = 0.5522847498307936;
        let [u, v] = [x + w, y + h];
        path.add('M', &[[x + r, y]]);
        path.add('L', &[[u - r, y]]);
        path.add('C', &[[u - r + k * r, y], [u, y + s - k * s], [u, y + s]]);
        path.add('L', &[[u, v - s]]);
        path.add('C', &[[u, v - s + k * s], [u - r + k * r, v], [u - r, v]]);
        path.add('L', &[[x + r, v]]);
        path.add('C', &[[x + r - k * r, v], [x, v - s + k * s], [x, v - s]]);
        path.add('L', &[[x, y + s]]);
        path.add('C', &[[x, y + s - k * s], [x + r - k * r, y], [x + r, y]]);
        path.add('Z', &[]);
        path
    }
    // SVG endpoint arcs use a rotated ellipse. Map the endpoints to its
    // unit circle and subdivide into cubics spanning at most a quarter turn.
    fn arc(
        &mut self,
        start: Point,
        end: Point,
        radii: Point,
        rotation: f64,
        large: bool,
        sweep: bool,
    ) {
        if start == end {
            return;
        }
        let [mut rx, mut ry] = radii.map(f64::abs);
        if rx < 1e-10 || ry < 1e-10 {
            self.add('L', &[end]);
            return;
        }
        let (s, c) = rotation.to_radians().sin_cos();
        let dx = (start[0] - end[0]) / 2.;
        let dy = (start[1] - end[1]) / 2.;
        let mut a = (c * dx + s * dy) / rx;
        let mut b = (-s * dx + c * dy) / ry;
        let factor = a.hypot(b).max(1.);
        rx *= factor;
        ry *= factor;
        a /= factor;
        b /= factor;
        let ratio =
            ((1. / (a * a + b * b) - 1.).max(0.)).sqrt() * if large == sweep { -1. } else { 1. };
        let cx = b * ratio;
        let cy = -a * ratio;
        let x = (start[0] + end[0]) / 2. + rx * cx * c - ry * cy * s;
        let y = (start[1] + end[1]) / 2. + rx * cx * s + ry * cy * c;
        let start_angle = (b - cy).atan2(a - cx);
        let mut delta = (-b - cy).atan2(-a - cx) - start_angle;
        if sweep && delta < 0. {
            delta += std::f64::consts::TAU
        }
        if !sweep && delta > 0. {
            delta -= std::f64::consts::TAU
        }
        let count = ((delta.abs() / FRAC_PI_2).ceil() as usize).clamp(1, 4);
        let step = delta / (count as f64);
        let k = 4. / 3. * (step / 4.).tan();
        let point = |angle: f64, t: f64| {
            let (sin, cos) = angle.sin_cos();
            let u = rx * (cos - t * sin);
            let v = ry * (sin + t * cos);
            [x + u * c - v * s, y + u * s + v * c]
        };
        for i in 0..count {
            let a = start_angle + i as f64 * step;
            let b = a + step;
            self.add(
                'C',
                &[
                    point(a, k),
                    point(b, -k),
                    if i + 1 == count { end } else { point(b, 0.) },
                ],
            );
        }
    }
    pub fn parse(s: &str) -> Res<Self> {
        let mut cur = Cursor(s);
        let mut path = Self::default();
        let mut cmd = b' ';
        let mut p = [0., 0.];
        let mut start = p;
        let mut cubic = None;
        let mut quad = None;
        while let Some(ch) = cur.peek() {
            if path.commands.len() >= 32768 {
                return Err("单条路径过于复杂，请先简化路径".into());
            }
            if ch.is_ascii_alphabetic() {
                cmd = cur.one()?
            }
            let base = if cmd.is_ascii_lowercase() {
                p
            } else {
                [0., 0.]
            };
            let op = cmd.to_ascii_uppercase();
            if path.commands.is_empty() && op != b'M' {
                return Err("SVG 路径必须从 M 开始".into());
            }
            let reflect = |q: Point| [2. * p[0] - q[0], 2. * p[1] - q[1]];
            let (last_c, last_q) = (cubic.take(), quad.take());
            match op {
                b'M' => {
                    p = cur.pair(base)?;
                    start = p;
                    path.add('M', &[p]);
                    cmd = if cmd == b'm' { b'l' } else { b'L' };
                }
                b'H' | b'V' | b'L' => {
                    match op {
                        b'H' => p[0] = base[0] + cur.number()?,
                        b'V' => p[1] = base[1] + cur.number()?,
                        _ => p = cur.pair(base)?,
                    }
                    path.add('L', &[p]);
                }
                b'C' | b'S' => {
                    let a = if op == b'S' {
                        last_c.map_or(p, reflect)
                    } else {
                        cur.pair(base)?
                    };
                    let b = cur.pair(base)?;
                    p = cur.pair(base)?;
                    path.add('C', &[a, b, p]);
                    cubic = Some(b);
                }
                b'Q' | b'T' => {
                    let a = if op == b'T' {
                        last_q.map_or(p, reflect)
                    } else {
                        cur.pair(base)?
                    };
                    p = cur.pair(base)?;
                    path.add('Q', &[a, p]);
                    quad = Some(a);
                }
                b'A' => {
                    let radii = cur.pair([0., 0.])?;
                    let angle = cur.number()?;
                    let large = cur.flag()?;
                    let sweep = cur.flag()?;
                    let end = cur.pair(base)?;
                    path.arc(p, end, radii, angle, large, sweep);
                    p = end;
                }
                b'Z' => {
                    path.add('Z', &[]);
                    p = start;
                    cmd = b' ';
                }
                _ => return Err("无法识别 SVG 路径指令".into()),
            }
        }
        Ok(path)
    }
    pub fn draw(
        mut self,
        page: &mut Page,
        t: Affine,
        name: &str,
        fill: Option<&str>,
        stroke: Option<&str>,
        sw: f64,
    ) -> Res<String> {
        let lo = [f64::INFINITY; 2];
        let hi = [f64::NEG_INFINITY; 2];
        let (mut lo, mut hi) = (lo, hi);
        for pt in &mut self.points {
            *pt = t.map(*pt).map(g::round);
            for i in 0..2 {
                if !pt[i].is_finite() {
                    return Err("SVG 路径坐标无效".into());
                }
                lo[i] = lo[i].min(pt[i]);
                hi[i] = hi[i].max(pt[i]);
            }
        }
        let [w, h] = [0, 1].map(|i| g::round(hi[i] - lo[i]).max(0.05));
        let mut d = String::new();
        let mut pts = self.points.into_iter();
        for c in self.commands {
            if !d.is_empty() {
                d.push(' ')
            }
            d.push(c);
            let count = match c {
                'C' => 3,
                'Q' => 2,
                'Z' => 0,
                _ => 1,
            };
            for [x, y] in pts.by_ref().take(count) {
                write!(d, " {} {}", g::round(x - lo[0]), g::round(y - lo[1])).unwrap();
            }
            if d.len() > 256 * 1024 {
                return Err("路径过长，请先分解为多个对象".into());
            }
        }
        page.path_bytes += d.len();
        if page.path_bytes > 4 * 1024 * 1024 {
            return Err("单页矢量数据超过 4 MiB".into());
        }
        let sw = if sw > 0. { g::round(sw).max(0.001) } else { 0. };
        let p = json!({"d":d,"w":w,"h":h,"sw":sw,"fill":fill.is_some(),"stroke":stroke.is_some()});
        let style = json!({"fill":fill.unwrap_or(g::PALE),"accent":stroke.unwrap_or(g::INK)});
        page.node("core.vector", name, [lo[0], lo[1], w, h], p, style)
    }
}

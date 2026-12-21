//! Parse and validate geometry once. Each backend supplies only path
//! construction, exact bounds and its native color representation.
use crate::{
    bounds::*,
    coord, number,
    path::{Color, NativePath},
    svg::num,
    text::Label,
    Budget, Failure, Result, LIMIT,
};
use serde_json::Value;
use std::fmt::Write;

pub struct Ink {
    pub name: String,
    pub color: Option<Color>,
}
impl Ink {
    fn parse(value: Option<&Value>) -> Result<Self> {
        if value.is_none() || value.and_then(Value::as_str) == Some("none") {
            return Ok(Self {
                name: "none".into(),
                color: None,
            });
        }
        let error = || Failure::new("颜色仅接受 #RRGGBB 或 none", "INVALID_COLOR");
        let s = value
            .and_then(Value::as_str)
            .filter(|s| {
                s.len() == 7
                    && s.starts_with('#')
                    && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
            })
            .ok_or_else(error)?;
        let color = crate::path::color(s)?;
        Ok(Self {
            name: s.to_owned(),
            color: Some(color),
        })
    }
}
pub enum Shape {
    Image(crate::photo::Photo),
    Label(Label),
    Path { raw: NativePath, svg: String },
}
pub struct Gradient {
    pub start: Point,
    pub end: Point,
    pub color: String,
    #[cfg(target_os = "macos")]
    pub raw: Color,
}
impl Gradient {
    fn parse(value: &Value, first: &Ink) -> Result<Self> {
        let axis = &value["axis"];
        let second = Ink::parse(value.get("end"))?;
        if first.color.is_none()
            || second.color.is_none()
            || axis.as_array().is_none_or(|a| a.len() != 4)
        {
            return Err(Failure::invalid("渐变填充无效"));
        }
        let at = |i: usize| number(&axis[i], "axis", -LIMIT, LIMIT);
        let start = Point {
            x: at(0)?,
            y: at(1)?,
        };
        let end = Point {
            x: at(2)?,
            y: at(3)?,
        };
        if (end.x - start.x).hypot(end.y - start.y) < 1e-7 {
            return Err(Failure::invalid("渐变方向无效"));
        }
        #[cfg(target_os = "macos")]
        let raw = crate::path::gradient(&first.name, &second.name)?;
        Ok(Self {
            start,
            end,
            color: second.name,
            #[cfg(target_os = "macos")]
            raw,
        })
    }
}
fn transform(input: &Value) -> Result<Transform> {
    let at = |i: usize| number(&input[i], "matrix", -3., 3.);
    let m = Transform {
        a: at(0)?,
        b: at(1)?,
        c: at(2)?,
        d: at(3)?,
        tx: number(&input[4], "tx", -LIMIT, LIMIT)?,
        ty: number(&input[5], "ty", -LIMIT, LIMIT)?,
    };
    if input.as_array().is_none_or(|a| a.len() != 6)
        || ((m.a * m.d - m.b * m.c).abs() - 1.).abs() > 1e-6
    {
        return Err(Failure::invalid("图形变换无效"));
    }
    Ok(m)
}
pub(super) fn transformed_bounds(m: Transform, rect: Rect) -> Rect {
    let (cx, cy) = (rect.origin.x + rect.w / 2., rect.origin.y + rect.h / 2.);
    let (w, h) = (
        rect.w * m.a.abs() + rect.h * m.c.abs(),
        rect.w * m.b.abs() + rect.h * m.d.abs(),
    );
    Rect::new(
        m.a * cx + m.c * cy + m.tx - w / 2.,
        m.b * cx + m.d * cy + m.ty - h / 2.,
        w,
        h,
    )
}
pub struct Part {
    pub id: String,
    pub fill: Ink,
    pub stroke: Ink,
    pub sw: f64,
    pub dash: Vec<f64>,
    pub bounds: Rect,
    pub shape: Shape,
    pub matrix: Option<Box<Transform>>,
    pub opacity: f64,
    pub shade: Option<f64>,
    pub gradient: Option<Box<Gradient>>,
}
impl Part {
    pub fn parse(fields: &Value, budget: &mut Budget) -> Result<Self> {
        let fill = Ink::parse(fields.get("fill"))?;
        let stroke = Ink::parse(fields.get("stroke"))?;
        let sw = fields
            .get("sw")
            .map(|v| number(v, "sw", 0., 100.))
            .transpose()?
            .unwrap_or(0.25);
        let sw = if stroke.color.is_some() { sw } else { 0. };
        let kind = fields["kind"]
            .as_str()
            .ok_or_else(|| Failure::invalid("缺少图元类型"))?;
        let dash = match fields.get("dash") {
            Some(Value::Array(v)) if v.len() <= 32 && (v.is_empty() || kind == "path") => v
                .iter()
                .map(|n| number(n, "dash", 0.01, 1000.))
                .collect::<Result<Vec<_>>>()?,
            None => vec![],
            _ => return Err(Failure::invalid("虚线样式无效")),
        };
        let shape = match kind {
            "image" => Shape::Image(crate::photo::Photo::parse(fields, budget)?),
            "text" => {
                if stroke.color.is_some() || fill.color.is_none() {
                    return Err(Failure::invalid("文字需要填色且不支持描边"));
                }
                Shape::Label(Label::parse(fields, budget)?)
            }
            "rect" | "ellipse" => {
                let x = coord(fields, "x")?;
                let y = coord(fields, "y")?;
                let w = number(&fields["w"], "w", 1e-6, LIMIT)?;
                let h = number(&fields["h"], "h", 1e-6, LIMIT)?;
                let frame = Rect::new(x, y, w, h);
                if kind == "ellipse" {
                    let raw = NativePath::ellipse(frame)?;
                    let svg = format!(
                        r#"ellipse cx="{}" cy="{}" rx="{}" ry="{}""#,
                        num(x + w / 2.),
                        num(y + h / 2.),
                        num(w / 2.),
                        num(h / 2.)
                    );
                    Shape::Path { raw, svg }
                } else {
                    let r = fields
                        .get("r")
                        .map(|v| number(v, "r", 0., LIMIT))
                        .transpose()?
                        .unwrap_or(0.);
                    let rx = r.min(w / 2.);
                    let ry = r.min(h / 2.);
                    let raw = NativePath::rect(frame, rx, ry)?;
                    let svg = format!(
                        r#"rect x="{}" y="{}" width="{}" height="{}" rx="{}" ry="{}""#,
                        num(x),
                        num(y),
                        num(w),
                        num(h),
                        num(rx),
                        num(ry)
                    );
                    Shape::Path { raw, svg }
                }
            }
            "path" => {
                let d = fields["d"]
                    .as_str()
                    .ok_or_else(|| Failure::invalid("路径缺少 d"))?;
                if d.len() > 512 * 1024 || budget.path_bytes < d.len() {
                    return Err(Failure::limit("路径过长，请简化路径"));
                }
                budget.path_bytes -= d.len();
                let mut parser = Parser {
                    input: d.as_bytes(),
                    offset: 0,
                };
                let (raw, canonical, length) = parser.parse(&mut budget.path_commands)?;
                if !dash.is_empty() {
                    budget.dash_segments -= length * dash.len() as f64 / dash.iter().sum::<f64>();
                    if budget.dash_segments < 0. {
                        return Err(Failure::limit("虚线过密，请增大间隔或缩短路径"));
                    }
                }
                Shape::Path {
                    raw,
                    svg: format!(r#"path d="{canonical}""#),
                }
            }
            _ => return Err(Failure::new("不支持此图元类型", "UNSUPPORTED_PART")),
        };
        let matrix = fields
            .get("matrix")
            .map(transform)
            .transpose()?
            .map(Box::new);
        let opacity = fields
            .get("opacity")
            .map(|v| number(v, "opacity", 0., 1.))
            .transpose()?
            .unwrap_or(1.);
        let shade = fields
            .get("shadowOpacity")
            .map(|v| number(v, "shadowOpacity", 0., 1.))
            .transpose()?;
        let gradient = fields
            .get("gradient")
            .map(|v| Gradient::parse(v, &fill))
            .transpose()?
            .map(Box::new);
        if gradient.is_some() && !matches!(&shape, Shape::Path { .. }) {
            return Err(Failure::invalid("渐变填充需要路径"));
        }
        let transformed = |r: Rect| matrix.as_ref().map_or(r, |m| transformed_bounds(**m, r));
        let bounds = match &shape {
            Shape::Image(img) => transformed(img.frame),
            Shape::Label(line) => transformed(line.bounds),
            Shape::Path { raw, .. } => {
                if let Some(m) = matrix.as_deref() {
                    let r = raw.transformed_bounds(m)?;
                    let (x, y) = (m.a.hypot(m.c) * sw / 2., m.b.hypot(m.d) * sw / 2.);
                    Rect::new(r.origin.x - x, r.origin.y - y, r.w + 2. * x, r.h + 2. * y)
                } else {
                    raw.bounds().expand(sw / 2.)
                }
            }
        };
        Ok(Self {
            id: String::new(),
            matrix,
            opacity,
            shade,
            gradient,
            fill,
            stroke,
            sw,
            dash,
            bounds,
            shape,
        })
    }
}
struct Parser<'a> {
    input: &'a [u8],
    offset: usize,
}
impl Parser<'_> {
    fn error(&self) -> Failure {
        Failure::new(
            format!(
                "第 {} 字节附近的路径无效，仅接受绝对坐标 M、L、H、V、Q、C、Z",
                self.offset + 1
            ),
            "INVALID_PATH",
        )
    }
    fn peek(&self) -> Option<u8> {
        self.input.get(self.offset).copied()
    }
    fn spaces(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.offset += 1;
        }
    }
    fn digits(&mut self) -> bool {
        let begin = self.offset;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.offset += 1;
        }
        self.offset != begin
    }
    fn sign(&mut self) {
        if matches!(self.peek(), Some(b'-' | b'+')) {
            self.offset += 1;
        }
    }
    fn number(&mut self, comma: bool) -> Result<f64> {
        self.spaces();
        if comma && self.peek() == Some(b',') {
            self.offset += 1;
            self.spaces();
        }
        let start = self.offset;
        self.sign();
        let integer = self.digits();
        if self.peek() == Some(b'.') {
            self.offset += 1;
            if !self.digits() && !integer {
                return Err(self.error());
            }
        } else if !integer {
            return Err(self.error());
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.offset += 1;
            self.sign();
            if !self.digits() {
                return Err(self.error());
            }
        }
        if self.offset - start > 48 {
            return Err(self.error());
        }
        std::str::from_utf8(&self.input[start..self.offset])
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|x| x.abs() <= LIMIT)
            .ok_or_else(|| self.error())
    }
    fn point(&mut self, comma: bool) -> Result<Point> {
        Ok(Point {
            x: self.number(comma)?,
            y: self.number(true)?,
        })
    }
    fn parse(&mut self, budget: &mut usize) -> Result<(NativePath, String, f64)> {
        fn distance(a: Point, b: Point) -> f64 {
            (b.x - a.x).hypot(b.y - a.y)
        }
        let mut output = String::with_capacity(self.input.len());
        let mut repeat = None;
        let mut has_segment = false;
        let mut length = 0.;
        let mut commands = 0;
        let mut path = NativePath::new()?;
        self.spaces();
        while let Some(b) = self.peek() {
            let explicit = matches!(b, b'M' | b'L' | b'H' | b'V' | b'Q' | b'C' | b'Z');
            let op = if explicit {
                b
            } else {
                repeat.ok_or_else(|| self.error())?
            };
            if commands == 0 && op != b'M' {
                return Err(self.error());
            }
            if *budget == 0 || commands >= 32_000 {
                return Err(Failure::limit("路径段数超出预算，请简化路径"));
            }
            *budget -= 1;
            commands += 1;
            if explicit {
                self.offset += 1;
            }
            repeat = match op {
                b'M' => Some(b'L'),
                b'Z' => None,
                _ => Some(op),
            };
            output.push(op as char);
            {
                let mut previous = path.current();
                match op {
                    b'M' | b'L' => {
                        let q = self.point(!explicit)?;
                        if op == b'M' {
                            path.move_to(q)
                        } else {
                            path.line_to(q)
                        }
                        write!(output, "{} {}", num(q.x), num(q.y)).unwrap();
                    }
                    b'H' | b'V' => {
                        let v = self.number(!explicit)?;
                        if op == b'H' {
                            path.line_to(Point {
                                x: v,
                                y: previous.y,
                            })
                        } else {
                            path.line_to(Point {
                                x: previous.x,
                                y: v,
                            })
                        }
                        output.push_str(&num(v));
                    }
                    b'Q' | b'C' => {
                        let a = self.point(!explicit)?;
                        let b = self.point(true)?;
                        // The control polygon bounds the dash expansion of
                        // loops whose endpoint chord alone would be zero.
                        length += distance(previous, a);
                        previous = a;
                        write!(
                            output,
                            "{} {} {} {}",
                            num(a.x),
                            num(a.y),
                            num(b.x),
                            num(b.y)
                        )
                        .unwrap();
                        if op == b'Q' {
                            path.quad_to(a, b);
                        } else {
                            let c = self.point(true)?;
                            length += distance(a, b);
                            previous = b;
                            path.curve_to(a, b, c);
                            write!(output, " {} {}", num(c.x), num(c.y)).unwrap();
                        }
                    }
                    b'Z' => path.close(),
                    _ => return Err(self.error()),
                }
                if op != b'M' {
                    length += distance(previous, path.current());
                }
                if !matches!(op, b'M' | b'Z') {
                    has_segment = true;
                }
            }
            self.spaces();
        }
        if !has_segment {
            return Err(self.error());
        }
        Ok((path, output, length))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn repeated_bezier_coordinates_each_consume_one_command() {
        let path = json!({
            "kind":"path",
            "d":"M0 1Q2.0 4 5 5,7 8 9 10C11 12 13 14 15 16,1e1 2 3 4 5 6"
        });
        let mut budget = Budget {
            path_commands: 5,
            ..Budget::default()
        };
        Part::parse(&path, &mut budget).unwrap();
        assert_eq!(budget.path_commands, 0);
        budget.path_commands = 4;
        let rejected = Part::parse(&path, &mut budget)
            .err()
            .expect("five commands");
        assert_eq!(rejected.code, "RESOURCE_LIMIT");
    }
}

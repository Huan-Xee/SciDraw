//! Convert the small, non-executable geometry subset produced by the
//! bundled TeX renderer into portable vector primitives. The stored paths
//! are absolute coordinates in 1000 units/em, with the origin at top left.
//! A saved formula never depends on MathJax being loaded for display/export.
use super::*;
use std::fmt::Write;

const ENGINE: &str = "MathJax 3.2.2";
const PATH_BYTES: usize = 512 * 1024;
const MAX_ELEMENTS: usize = 512;
const EXTENT: f64 = 300_000.;
fn check(ok: bool) -> Result<()> {
    ok.then_some(())
        .ok_or_else(|| syntax("公式矢量无效或过于复杂，请检查源式"))
}
fn metric(v: &V) -> Result<f64> {
    v.as_f64()
        .filter(|x| x.abs() <= EXTENT)
        .ok_or_else(|| syntax("公式尺寸超出限制"))
}
fn source(value: &V) -> Result<()> {
    let s = text(value);
    if s.trim().is_empty()
        || s.encode_utf16().count() > 2048
        || s.chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(syntax("请输入 1 至 2048 字的 LaTeX 数学公式"));
    }
    Ok(())
}

// Only nested translations and scale operations are produced by this
// renderer. Reject arbitrary SVG transforms, styles and resource references.
#[derive(Clone, Copy)]
struct Transform {
    x: f64,
    y: f64,
    sx: f64,
    sy: f64,
}
impl Transform {
    fn point(self, x: f64, y: f64) -> Result<[f64; 2]> {
        let p = [round(self.x + self.sx * x), round(self.y + self.sy * y)];
        check(p.iter().all(|v| v.abs() <= EXTENT))?;
        Ok(p)
    }
    fn apply(mut self, transforms: &V) -> Result<Self> {
        let list = array(transforms);
        check(transforms.is_array() && list.len() <= 64)?;
        for value in list {
            let mut s = text(value).trim();
            check(value.is_string() && s.len() <= 256)?;
            while !s.is_empty() {
                let (cmd, args) = s.split_once('(').ok_or_else(|| syntax("无效的公式变换"))?;
                let (params, rest) = args
                    .split_once(')')
                    .ok_or_else(|| syntax("无效的公式变换"))?;
                let mut args = params.split([',', ' ']).filter(|s| !s.is_empty()).map(|n| {
                    n.parse::<f64>()
                        .ok()
                        .filter(|v| v.abs() <= EXTENT)
                        .ok_or_else(|| syntax("无效的公式坐标"))
                });
                let a = args.next().ok_or_else(|| syntax("公式变换缺少参数"))??;
                let b = args.next().transpose()?;
                check(args.next().is_none())?;
                match cmd.trim() {
                    "translate" => {
                        self.x += a * self.sx;
                        self.y += b.unwrap_or(0.) * self.sy;
                    }
                    "scale" => {
                        self.sx *= a;
                        self.sy *= b.unwrap_or(a);
                    }
                    _ => return Err(syntax("不支持该公式变换")),
                }
                check(self.sx.abs() <= EXTENT && self.sy.abs() <= EXTENT)?;
                s = rest.trim_start()
            }
        }
        Ok(self)
    }
}
struct Path<'a> {
    input: &'a [u8],
    i: usize,
}
impl Path<'_> {
    fn peek(&self) -> Option<u8> {
        self.input.get(self.i).copied()
    }
    fn spaces(&mut self) {
        while matches!(self.peek(), Some(b' ' | b',')) {
            self.i += 1;
        }
    }
    fn read(&mut self) -> Result<f64> {
        self.spaces();
        let start = self.i;
        if matches!(self.peek(), Some(b'+' | b'-')) {
            self.i += 1;
        }
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        if self.peek() == Some(b'.') {
            self.i += 1;
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.i += 1;
            }
        }
        check(self.i > start && self.i - start <= 32)?;
        std::str::from_utf8(&self.input[start..self.i])
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|v| v.abs() <= EXTENT)
            .ok_or_else(|| syntax("公式路径无效"))
    }
    fn pair(&mut self) -> Result<[f64; 2]> {
        Ok([self.read()?, self.read()?])
    }
    // Expand compact paths (notably the quadratic 'T' shorthand), inserting
    // separators before coordinates so a translated minus cannot join digits.
    fn convert(&mut self, tr: Transform, out: &mut String) -> Result<()> {
        let mut previous = None;
        let mut next = None;
        let mut xy = [0., 0.];
        let mut start = [0., 0.];
        let mut segments = 0;
        self.spaces();
        check(self.peek() == Some(b'M'))?;
        while let Some(c) = self.peek() {
            let cmd = if c.is_ascii_alphabetic() {
                self.i += 1;
                c
            } else {
                next.ok_or_else(|| syntax("公式路径缺少命令"))?
            };
            next = Some(cmd);
            let old = previous.take();
            match cmd {
                b'M' | b'L' | b'H' | b'V' => {
                    xy = match cmd {
                        b'H' => [self.read()?, xy[1]],
                        b'V' => [xy[0], self.read()?],
                        _ => self.pair()?,
                    };
                    let [x, y] = tr.point(xy[0], xy[1])?;
                    if cmd == b'M' {
                        start = xy;
                        next = Some(b'L');
                        write!(out, "M{x} {y}").unwrap();
                    } else {
                        segments += 1;
                        write!(out, "L{x} {y}").unwrap();
                    }
                }
                b'Q' | b'T' => {
                    let p = old.unwrap_or(xy);
                    let ctrl = if cmd == b'Q' {
                        self.pair()?
                    } else {
                        [2. * xy[0] - p[0], 2. * xy[1] - p[1]]
                    };
                    previous = Some(ctrl);
                    xy = self.pair()?;
                    let [cx, cy] = tr.point(ctrl[0], ctrl[1])?;
                    let [x, y] = tr.point(xy[0], xy[1])?;
                    write!(out, "Q{cx} {cy} {x} {y}").unwrap();
                    segments += 1;
                }
                b'C' => {
                    let a = tr.point(self.read()?, self.read()?)?;
                    let b = tr.point(self.read()?, self.read()?)?;
                    xy = self.pair()?;
                    let p = tr.point(xy[0], xy[1])?;
                    write!(
                        out,
                        "C{} {} {} {} {} {}",
                        a[0], a[1], b[0], b[1], p[0], p[1]
                    )
                    .unwrap();
                    segments += 1;
                }
                b'Z' => {
                    out.push('Z');
                    xy = start;
                    next = None;
                }
                _ => return Err(syntax("公式路径包含无效命令")),
            }
            check(out.len() <= PATH_BYTES && segments <= 16_000)?;
            self.spaces();
        }
        check(segments > 0)
    }
}

// Store only closed, filled paths for rules, fraction bars and boxed math.
// Horizontal and vertical table lines share the same representation.
fn rect(tr: Transform, out: &mut String, x: f64, y: f64, w: f64, h: f64) -> Result<()> {
    check(w >= 0. && h >= 0.)?;
    if w == 0. || h == 0. {
        return Ok(());
    }
    let [a, b] = tr.point(x, y)?;
    let [c, d] = tr.point(x + w, y + h)?;
    write!(out, "M{a} {b}L{c} {b}L{c} {d}L{a} {d}Z").unwrap();
    Ok(())
}

fn outline(e: &V, tr: Transform, out: &mut String, labels: &mut Vec<V>) -> Result<()> {
    let n = |k: &str| metric(&e[k]);
    match text(&e["kind"]) {
        "path" => {
            let d = text(&e["d"]);
            check(d.len() <= 65_536)?;
            Path {
                input: d.as_bytes(),
                i: 0,
            }
            .convert(tr, out)?;
        }
        "rect" => {
            let (x, y, w, h) = (n("x")?, n("y")?, n("w")?, n("h")?);
            let sw = n("stroke")?;
            if sw > 0. {
                let half = sw / 2.;
                for v in [y, y + h] {
                    rect(tr, out, x - half, v - half, w + sw, sw)?;
                }
                for u in [x, x + w] {
                    rect(tr, out, u - half, y, sw, h)?;
                }
            } else {
                rect(tr, out, x, y, w, h)?;
            }
        }
        "line" => {
            let (x, y, x2, y2, sw) = (n("x1")?, n("y1")?, n("x2")?, n("y2")?, n("stroke")?);
            let (dx, dy) = (x2 - x, y2 - y);
            if dx == 0. {
                rect(tr, out, x - sw / 2., y.min(y2), sw, dy.abs())?;
            } else if dy == 0. {
                rect(tr, out, x.min(x2), y - sw / 2., dx.abs(), sw)?;
            } else {
                let r = sw * 0.5 / dx.hypot(dy);
                let (u, v) = (-dy * r, dx * r);
                for (cmd, a, b) in [
                    ('M', x + u, y + v),
                    ('L', x2 + u, y2 + v),
                    ('L', x2 - u, y2 - v),
                    ('L', x - u, y - v),
                ] {
                    let [px, py] = tr.point(a, b)?;
                    write!(out, "{cmd}{px} {py}").unwrap();
                }
                out.push('Z');
            }
        }
        "text" => {
            let [x, y] = tr.point(n("x")?, n("y")?)?;
            let size = round(n("size")? * tr.sy.abs());
            labels.push(json!({"x":number(x),"y":number(y),"size":number(size),"text":e["text"]}));
        }
        _ => return Err(syntax("无法转换该数学符号")),
    }
    Ok(())
}

pub(crate) fn prepare(input: &V, view: &V, elements: &V) -> Result<V> {
    source(input)?;
    check(array(view).len() == 4 && elements.is_array() && array(elements).len() <= MAX_ELEMENTS)?;
    let (x, y, w, h) = (
        metric(&view[0])?,
        metric(&view[1])?,
        metric(&view[2])?,
        metric(&view[3])?,
    );
    let tr = Transform {
        x: -x,
        y: -y,
        sx: 1.,
        sy: 1.,
    };
    let mut labels = vec![];
    let mut paths = vec![];
    let mut total = 0;
    for leaf in array(elements) {
        let mut path = String::new();
        outline(leaf, tr.apply(&leaf["transforms"])?, &mut path, &mut labels)?;
        total += path.len();
        check(total <= PATH_BYTES)?;
        if !path.is_empty() {
            paths.push(path);
        }
    }
    let value = json!({"text":input,"tex":{
        "engine":ENGINE,"baseline":number(-y),"width":number(w),"height":number(h),
        "paths":paths,"labels":labels
    }});
    validate(&value)?;
    Ok(value)
}

pub(crate) fn validate(params: &V) -> Result<()> {
    keys(params, "text tex")?;
    source(&params["text"])?;
    let tex = &params["tex"];
    keys(tex, "engine baseline width height paths labels")?;
    check(
        tex["engine"] == ENGINE
            && num(&tex["width"], 1., EXTENT)
            && num(&tex["height"], 1., EXTENT)
            && num(&tex["baseline"], -EXTENT, EXTENT)
            && tex["paths"].is_array()
            && tex["labels"].is_array(),
    )?;
    let paths = array(&tex["paths"]);
    let labels = array(&tex["labels"]);
    check((1..=MAX_ELEMENTS).contains(&(paths.len() + labels.len())))?;
    let mut total = 0;
    let mut check_path = String::new();
    for item in paths {
        let d = text(item);
        total += d.len();
        check(total <= PATH_BYTES)?;
        check_path.clear();
        Path {
            input: d.as_bytes(),
            i: 0,
        }
        .convert(
            Transform {
                x: 0.,
                y: 0.,
                sx: 1.,
                sy: 1.,
            },
            &mut check_path,
        )?;
        check(check_path == d)?;
    }
    for label in labels {
        keys(label, "x y size text")?;
        metric(&label["x"])?;
        metric(&label["y"])?;
        check(
            num(&label["size"], 1., 20_000.)
                && string(&label["text"], 256)
                && !text(&label["text"]).is_empty(),
        )?;
    }
    Ok(())
}

pub(crate) fn draw(n: &V, size: f64, ink: &str) -> Result<V> {
    let tex = &n["params"]["tex"];
    let [x, y, w, h] = frame(n);
    let scale = size / 1000.;
    let left = x + (w - metric(&tex["width"])? * scale) * 0.5;
    let top = y + (h - metric(&tex["height"])? * scale) * 0.5;
    let mut parts = vec![];
    for path in array(&tex["paths"]) {
        let d = paths::transform(text(path), left, top, scale, scale)?;
        parts.push(json!({"id":n["id"],"kind":"path","d":d,"fill":ink}));
    }
    for label in array(&tex["labels"]) {
        let x = round(left + metric(&label["x"])? * scale);
        let y = round(top + metric(&label["y"])? * scale);
        let size = metric(&label["size"])? * scale;
        parts.push(json!({"id":n["id"],"kind":"text","x":x,"y":y,"size":size,"text":label["text"],"anchor":"start","fill":ink}));
    }
    Ok(V::Array(parts))
}

// Build one undoable transaction, including a frame that fits the actual
// expression measured at the selected point size. Never shrink locked frames.
pub(crate) fn operations(params: &V, node: &V, options: &V) -> Result<V> {
    validate(params)?;
    let board = &options["board"];
    let mut size = node["overrides"]["size"].as_f64().unwrap_or(8.);
    let old_size = size;
    if let Some(s) = options.get("size") {
        ensure(num(s, 3., 96.), "字号应在 3 到 96 pt 之间")?;
        size = real(s);
    }
    let [x, y, w, h] = frame(node);
    let extent = |key: &str| round(real(&params["tex"][key]) * size * PT / 1000. + 1.);
    let (mut width, mut height) = (extent("width"), extent("height"));
    let (pw, ph) = (metric(&board["widthMm"])?, metric(&board["heightMm"])?);
    let mut ops = vec![];
    let key = if node.is_null() {
        ops.push(json!({"op":"node.create","type":"core.math","bind":"$equation","params":params,"atMm":[0,0]}));
        "$equation"
    } else {
        ensure(
            node["type"] == "core.math" && node["locks"]["params"] != true && id(&node["id"]),
            "公式参数已锁定",
        )?;
        let key = text(&node["id"]);
        // A manually resized or publication-scaled frame must not be reset
        // simply because the user reopened the editor to inspect the source.
        if params == &node["params"] && size == old_size {
            return Ok(json!({"ops":[],"sizeMm":[w,h]}));
        }
        if params != &node["params"] {
            ops.push(json!({"op":"node.setParams","id":key,"patch":params}));
        }
        if node["locks"]["position"] == true {
            ensure(
                w >= width - 1. && h >= height - 1.,
                "公式超出固定选框，请先解锁或减小字号",
            )?;
            width = w;
            height = h;
        }
        key
    };
    ensure(
        width <= pw && height <= ph,
        "公式超出画板，请减小字号或放大画板",
    )?;
    if !node.is_null() && node["locks"]["position"] != true {
        let at = [
            round((x + (w - width) / 2.).clamp(0., pw - width)),
            round((y + (h - height) / 2.).clamp(0., ph - height)),
        ];
        if at != [x, y] {
            ops.push(json!({"op":"node.move","id":key,"atMm":at}));
        }
    }
    if width != w || height != h {
        ops.push(json!({"op":"node.resize","id":key,"patch":{"w":width,"h":height}}));
    }
    if old_size != size {
        ensure(node["locks"]["style"] != true, "公式样式已锁定")?;
        ops.push(json!({"op":"style.patch","id":key,"patch":{"size":size}}));
    }
    Ok(json!({"ops":ops,"sizeMm":[width,height]}))
}

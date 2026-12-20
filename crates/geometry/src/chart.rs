//! Recomputable charts for the Rust document engine and its WASM renderer.
//! Store source cells, mappings and physical style, never a screenshot.
use super::*;
use std::{collections::HashSet, fmt::Write};

struct Table<'a> {
    params: &'a V,
    labels: Vec<String>,
    x: Vec<Option<f64>>,
    numeric: bool,
    columns: Vec<Column>,
    low: f64,
    high: f64,
    missing: usize,
}
struct Column {
    name: String,
    values: Vec<Option<f64>>,
}
fn absent(s: &str) -> bool {
    matches!(s, "" | "." | "-" | "—")
        || ["na", "n/a", "null", "nan", "#n/a"]
            .iter()
            .any(|v| s.eq_ignore_ascii_case(v))
}
fn value(s: &str) -> Option<f64> {
    let x = s.trim().replace('−', "-").parse::<f64>().ok()?;
    (x == 0. || (1e-100..=1e100).contains(&x.abs())).then_some(x)
}
impl<'a> Table<'a> {
    fn parse(p: &'a V) -> Result<Self> {
        keys(
            p,
            "kind data header x series title xLabel yLabel palette legend markers values",
        )?;
        let kind = text(&p["kind"]);
        ensure(
            matches!(kind, "line" | "scatter" | "box" | "heat"),
            "请选择折线图、散点图、箱线图或热力图",
        )?;
        ensure(
            matches!(text(&p["palette"]), "ocean" | "contrast" | "mono"),
            "未识别的图表配色",
        )?;
        ensure(
            ["header", "legend", "markers", "values"]
                .iter()
                .all(|k| p[k].is_boolean()),
            "图表显示选项无效",
        )?;
        ensure(
            ["title", "xLabel", "yLabel"]
                .iter()
                .all(|k| string(&p[k], 120)),
            "图题和轴标题请使用 120 字以内的单行文字",
        )?;
        let header = p["header"] == true;
        let table = array(&p["data"]);
        let cols = table.first().map_or(0, |r| array(r).len());
        let start = usize::from(header);
        ensure(
            (1..=64).contains(&cols)
                && table.len() > start
                && table.len() <= 5001
                && table.len() * cols <= 30000,
            "表格需要至少一行数据，最多 5001 行、64 列、30000 个单元格",
        )?;
        let mut bytes = 0;
        for row in table {
            ensure(array(row).len() == cols, "表格的各行列数必须相同")?;
            for cell in array(row) {
                ensure(string(cell, 240), "单元格须为不超过 240 字的单行文本")?;
                bytes += text(cell).len();
            }
        }
        ensure(bytes <= 768 * 1024, "表格内容过大，请拆分后重试")?;
        let index = |v: &V| {
            v.as_u64()
                .filter(|&k| k < cols as u64)
                .map(|k| k as usize)
                .ok_or_else(|| invalid("所选数据列超出范围"))
        };
        let xcol = if p["x"].is_null() {
            None
        } else {
            Some(index(&p["x"])?)
        };
        let series = array(&p["series"]);
        let rows = &table[start..];
        let max = match kind {
            "heat" => 50,
            "box" => 16,
            _ => 8,
        };
        ensure(
            (1..=max).contains(&series.len()),
            &format!("请勾选 1 至 {max} 列数据"),
        )?;
        if kind == "heat" {
            ensure(
                rows.len() <= 70 && rows.len() * series.len() <= 2500,
                "热力图最多展示 70 行和 2500 个色块",
            )?
        }
        if kind == "scatter" {
            ensure(
                rows.len() * series.len() <= 12000,
                "散点图最多 12000 个点，请缩小范围",
            )?
        }
        let mut labels = vec![];
        let mut x = vec![];
        let mut numeric = true;
        for (i, row) in rows.iter().enumerate() {
            let name = xcol
                .map(|k| text(&row[k]).trim().to_owned())
                .unwrap_or_else(|| (i + 1).to_string());
            let n = value(&name);
            if n.is_none() && !absent(&name) {
                if kind == "scatter" {
                    return Err(invalid(&format!(
                        "散点图横坐标必须为数值，请检查第 {} 行",
                        i + start + 1
                    )));
                }
                numeric = false;
            }
            labels.push(name);
            x.push(n);
        }
        if !numeric {
            x = (0..rows.len()).map(|i| Some(i as f64)).collect();
        }
        let mut columns = vec![];
        let mut seen = HashSet::new();
        let (mut low, mut high, mut missing) = (f64::INFINITY, f64::NEG_INFINITY, 0);
        for col in series {
            let c = index(col)?;
            ensure(seen.insert(c), "数据列不能重复")?;
            let name = if header && !text(&table[0][c]).trim().is_empty() {
                text(&table[0][c]).trim().to_owned()
            } else {
                format!("列 {}", c + 1)
            };
            let mut values = Vec::with_capacity(rows.len());
            let mut valid = 0;
            for (i, row) in rows.iter().enumerate() {
                let s = text(&row[c]).trim();
                let number = if absent(s) {
                    None
                } else {
                    Some(value(s).ok_or_else(|| {
                        invalid(&format!(
                            "第 {} 行、第 {} 列不是有效数值，请修改或取消该列",
                            i + start + 1,
                            c + 1
                        ))
                    })?)
                };
                let n = if matches!(kind, "line" | "scatter") && x[i].is_none() {
                    None
                } else {
                    number
                };
                if let Some(v) = n {
                    low = low.min(v);
                    high = high.max(v);
                    valid += 1
                } else {
                    missing += 1;
                }
                values.push(n);
            }
            ensure(valid > 0, &format!("「{name}」没有可绘制的数值"))?;
            columns.push(Column { name, values });
        }
        Ok(Self {
            params: p,
            labels,
            x,
            numeric,
            columns,
            low,
            high,
            missing,
        })
    }
}

struct Five {
    min: f64,
    q1: f64,
    median: f64,
    q3: f64,
    max: f64,
    outliers: Vec<f64>,
    count: usize,
}
fn distribution(column: &Column) -> Five {
    let mut ordered: Vec<_> = column.values.iter().flatten().copied().collect();
    ordered.sort_by(f64::total_cmp);
    let count = ordered.len();
    // Linear sample quantiles (type 7); whiskers stop at actual observations.
    let q = |p: f64| {
        let at = p * (count - 1) as f64;
        let (lo, hi) = (ordered[at.floor() as usize], ordered[at.ceil() as usize]);
        lo + (hi - lo) * at.fract()
    };
    let (q1, median, q3) = (q(0.25), q(0.5), q(0.75));
    let fence = 1.5 * (q3 - q1);
    let (lo, hi) = (q1 - fence, q3 + fence);
    let min = ordered.iter().copied().find(|&n| n >= lo).unwrap_or(q1);
    let max = ordered
        .iter()
        .rev()
        .copied()
        .find(|&n| n <= hi)
        .unwrap_or(q3);
    let outliers = ordered
        .into_iter()
        .filter(|&v| v < min || v > max)
        .collect();
    Five {
        min,
        q1,
        median,
        q3,
        max,
        outliers,
        count,
    }
}
pub fn statistics(p: &V) -> Result<V> {
    let t = Table::parse(p)?;
    let mut result = json!({"missing":t.missing,"numericX":t.numeric,"min":t.low,"max":t.high,
        "series":t.columns.len(),"rows":t.labels.len()});
    if p["kind"] == "box" {
        result["groups"]=t.columns.iter().map(|col|{
            let s=distribution(col);
            json!({"name":col.name,"n":s.count,"lower":s.min,"q1":s.q1,"median":s.median,"q3":s.q3,"upper":s.max,"outliers":s.outliers.len()})
        }).collect();
    }
    Ok(result)
}
pub fn validate(n: &V) -> Result<()> {
    Table::parse(&n["params"])?;
    if let Some(f) = n.get("frameMm") {
        ensure(
            num(&f["w"], 5., 1000.) && num(&f["h"], 5., 1000.),
            "数据图表尺寸不得小于 5 mm",
        )?;
    }
    Ok(())
}

struct Axis {
    first: f64,
    last: f64,
    ticks: Vec<f64>,
}
impl Axis {
    fn new(mut lo: f64, mut hi: f64) -> Self {
        if hi == lo {
            let span = if lo == 0. { 1. } else { lo.abs() * 0.05 };
            lo -= span;
            hi += span;
        }
        let raw = (hi - lo) / 5.;
        let scale = 10f64.powf(raw.log10().floor());
        let step = [1., 2., 2.5, 5., 10.]
            .into_iter()
            .map(|n| n * scale)
            .find(|&v| v >= raw * (1. - 1e-12))
            .unwrap_or(10. * scale);
        let first = (lo / step + 1e-9).floor() * step;
        let last = (hi / step - 1e-9).ceil() * step;
        let count = (((last - first) / step).round() as usize).min(10);
        let ticks = (0..=count)
            .map(|i| {
                let n = first + i as f64 * step;
                if n.abs() < 1e-9 * step {
                    0.
                } else {
                    n
                }
            })
            .collect();
        Self { first, last, ticks }
    }
    fn at(&self, v: f64) -> f64 {
        ((v - self.first) / (self.last - self.first)).clamp(0., 1.)
    }
}
fn display(v: f64) -> String {
    if v == 0. {
        return "0".into();
    }
    if !(0.001..100000.).contains(&v.abs()) {
        let s = format!("{v:.3e}");
        let (m, p) = s.split_once('e').unwrap();
        return format!("{}e{p}", m.trim_end_matches('0').trim_end_matches('.'));
    }
    format!("{v:.6}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .into()
}
fn width(s: &str) -> f64 {
    s.chars().map(|c| if c.is_ascii() { 0.6 } else { 1. }).sum()
}
fn shorten(s: &str, max: f64) -> String {
    if width(s) <= max {
        return s.into();
    }
    let mut chars = 1.;
    let mut out = String::new();
    for ch in s.chars() {
        chars += if ch.is_ascii() { 0.6 } else { 1. };
        if chars > max {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}
const OCEAN: [&str; 8] = [
    "#225F9F", "#C75A27", "#008778", "#7C53B4", "#9C416B", "#6D812D", "#427D9B", "#8A562F",
];
const CONTRAST: [&str; 8] = [
    "#0072B2", "#D55E00", "#009E73", "#CC79A7", "#9A6900", "#5F4591", "#2E8092", "#292929",
];
const MONO: [&str; 8] = [
    "#1D2936", "#5A6775", "#8290A1", "#384553", "#9FA8B2", "#131C29", "#5D6169", "#8F989F",
];
fn mix(a: &str, b: &str, t: f64) -> String {
    let channel = |off: usize| {
        let read = |color: &str| u8::from_str_radix(&color[off..off + 2], 16).unwrap() as f64;
        let l = read(a);
        (l + (read(b) - l) * t.clamp(0., 1.)).round() as u8
    };
    format!("#{:02X}{:02X}{:02X}", channel(1), channel(3), channel(5))
}
struct Pen {
    parts: Vec<V>,
    u: f64,
    ink: String,
    palette: &'static [&'static str; 8],
    accent: String,
}
impl Pen {
    fn color(&self, i: usize) -> String {
        if i == 0 {
            self.accent.clone()
        } else {
            self.palette[i % 8].into()
        }
    }
    fn path(&mut self, d: String, color: &str, sw: f64) {
        self.parts
            .push(json!({"kind":"path","stroke":color,"fill":"none","sw":round(self.u*sw),"d":d}));
    }
    fn line(&mut self, from: [f64; 2], to: [f64; 2], color: &str, sw: f64) {
        self.path(
            format!(
                "M {} {} L {} {}",
                round(from[0]),
                round(from[1]),
                round(to[0]),
                round(to[1])
            ),
            color,
            sw,
        );
    }
    fn point(&mut self, x: f64, y: f64, color: &str, hollow: bool) {
        let r = self.u * 0.32;
        self.parts.push(
            json!({"kind":"ellipse","x":round(x-r),"y":round(y-r),"w":round(2.*r),"h":round(2.*r),
            "fill":if hollow{"#FFFFFF"}else{color},"stroke":color,"sw":round(self.u*0.085)}),
        );
    }
    fn rect(&mut self, [x, y, w, h]: [f64; 4], color: &str) {
        self.parts.push(json!({"kind":"rect","x":round(x),"y":round(y),"w":round(w.max(0.01)),"h":round(h.max(0.01)),"fill":color}));
    }
    fn label(&mut self, x: f64, y: f64, s: &str, anchor: &str, f: f64, max: f64) {
        let size = self.u * f;
        self.parts.push(json!({"kind":"text","x":round(x),"y":round(y),"size":round(size),
            "weight":if f>1.05{600}else{400},"fill":self.ink,"anchor":anchor,"text":shorten(s,max/size)}));
    }
}

struct Plot {
    l: f64,
    t: f64,
    w: f64,
    h: f64,
}
impl Plot {
    fn y(&self, v: f64, axis: &Axis) -> f64 {
        self.t + (1. - axis.at(v)) * self.h
    }
    fn axis(&self, pen: &mut Pen, axis: &Axis) {
        let u = pen.u;
        for &tick in &axis.ticks {
            let y = self.y(tick, axis);
            pen.line([self.l, y], [self.l + self.w, y], "#DDE4ED", 0.065);
            pen.label(
                self.l - u * 0.8,
                y + u * 0.32,
                &display(tick),
                "end",
                0.92,
                u * 6.,
            );
        }
        let (l, t, b, r) = (
            round(self.l),
            round(self.t),
            round(self.t + self.h),
            round(self.l + self.w),
        );
        pen.path(format!("M {l} {t} V {b} H {r}"), "#708297", 0.09);
    }
    fn curves(&self, pen: &mut Pen, t: &Table, axis: &Axis) {
        let u = pen.u;
        let labels_y = self.t + self.h + 1.65 * u;
        let scatter = t.params["kind"] == "scatter";
        let x_axis = if t.numeric {
            let mut low = f64::INFINITY;
            let mut high = f64::NEG_INFINITY;
            for v in t.x.iter().flatten() {
                low = low.min(*v);
                high = high.max(*v)
            }
            let scale = Axis::new(low, high);
            for &v in &scale.ticks {
                let x = self.l + self.w * scale.at(v);
                pen.line(
                    [x, self.t + self.h],
                    [x, self.t + self.h + u * 0.32],
                    "#708297",
                    0.09,
                );
                pen.label(
                    x,
                    labels_y,
                    &display(v),
                    "middle",
                    0.92,
                    self.w / scale.ticks.len() as f64,
                );
            }
            scale
        } else {
            let count = t.x.len();
            let interval = ((count as f64 * u * 5.5 / self.w).ceil() as usize).max(1);
            for i in (0..count).step_by(interval) {
                let x = self.l + self.w * (i as f64 + 0.5) / count as f64;
                if !t.labels[i].is_empty() {
                    pen.label(
                        x,
                        labels_y,
                        &t.labels[i],
                        "middle",
                        0.92,
                        self.w * interval as f64 / count as f64 - u * 0.35,
                    );
                }
            }
            Axis {
                first: -0.5,
                last: count as f64 - 0.5,
                ticks: vec![],
            }
        };
        for (j, col) in t.columns.iter().enumerate() {
            let color = pen.color(j);
            let mut line = String::new();
            let mut dots = vec![];
            let mut contiguous = false;
            let mut segments = 0;
            for (i, v) in col.values.iter().enumerate() {
                let (Some(y), Some(x)) = (v, t.x[i]) else {
                    contiguous = false;
                    continue;
                };
                let (x, y) = (
                    round(self.l + x_axis.at(x) * self.w),
                    round(self.y(*y, axis)),
                );
                if !scatter {
                    let command = if contiguous {
                        segments += 1;
                        'L'
                    } else {
                        'M'
                    };
                    write!(line, "{command} {x} {y} ").unwrap();
                }
                let isolated = !contiguous && col.values.get(i + 1).is_none_or(Option::is_none);
                if scatter || t.params["markers"] == true || isolated {
                    dots.push((x, y));
                }
                contiguous = true;
            }
            if segments > 0 {
                pen.path(line, &color, 0.16);
            }
            for (x, y) in dots {
                pen.point(x, y, &color, !scatter);
            }
        }
    }
    fn boxes(&self, pen: &mut Pen, t: &Table, axis: &Axis) {
        let u = pen.u;
        let step = self.w / t.columns.len() as f64;
        let r = (step * 0.28).min(u * 4.6);
        for (j, col) in t.columns.iter().enumerate() {
            let color = pen.color(j);
            let s = distribution(col);
            let x = self.l + step * (j as f64 + 0.5);
            let [bottom, q1, med, q3, top] =
                [s.min, s.q1, s.median, s.q3, s.max].map(|n| self.y(n, axis));
            for (a, b) in [(bottom, q1), (top, q3)] {
                if (a - b).abs() > 0.001 {
                    pen.line([x, a], [x, b], &color, 0.11);
                }
                pen.line([x - r * 0.6, a], [x + r * 0.6, a], &color, 0.11);
            }
            if q1 > q3 {
                pen.rect([x - r, q3, 2. * r, q1 - q3], &mix("#FFFFFF", &color, 0.19));
                let (l, r, y0, y1) = (round(x - r), round(x + r), round(q3), round(q1));
                pen.path(format!("M {l} {y0} H {r} V {y1} H {l} Z"), &color, 0.12);
            }
            pen.line([x - r, med], [x + r, med], &color, 0.23);
            for value in s.outliers {
                pen.point(x, self.y(value, axis), &color, true)
            }
            pen.label(
                x,
                self.t + self.h + u * 1.7,
                &col.name,
                "middle",
                0.95,
                step - 0.35 * u,
            );
        }
    }
    fn heat(&self, pen: &mut Pen, t: &Table) {
        let (cw, ch) = (
            self.w / t.columns.len() as f64,
            self.h / t.labels.len() as f64,
        );
        let u = pen.u;
        let color = |p: f64| {
            let (a, b, c) = match text(&t.params["palette"]) {
                "contrast" => ("#275C98", "#FAF9F5", "#B94B30"),
                "mono" => ("#F2F4F6", "#A3ADB8", "#1C2B3D"),
                _ => ("#EDF6F6", "#54B3AB", "#12386C"),
            };
            if p < 0.5 {
                mix(a, b, p * 2.)
            } else {
                mix(b, c, p * 2. - 1.)
            }
        };
        let rows = ((u * 1.28 / ch).ceil() as usize).max(1);
        let cols = ((u * 2.5 / cw).ceil() as usize).max(1);
        for i in (0..t.labels.len()).step_by(rows) {
            let y = self.t + (i as f64 + 0.5) * ch + u * 0.33;
            if !t.labels[i].is_empty() {
                pen.label(self.l - u * 0.7, y, &t.labels[i], "end", 0.88, u * 7.8);
            }
        }
        for (j, col) in t.columns.iter().enumerate() {
            let x = self.l + j as f64 * cw;
            if j % cols == 0 {
                pen.label(
                    x + cw / 2.,
                    self.t + self.h + 1.45 * u,
                    &col.name,
                    "middle",
                    0.9,
                    cw * cols as f64 - u * 0.2,
                );
            }
            for (i, &v) in col.values.iter().enumerate() {
                let y = self.t + i as f64 * ch;
                let gap = (0.075 * u).min(cw.min(ch) * 0.07);
                let fraction = |n: f64| {
                    if t.low < t.high {
                        (n - t.low) / (t.high - t.low)
                    } else {
                        0.5
                    }
                };
                let fill = v
                    .map(|n| color(fraction(n)))
                    .unwrap_or_else(|| "#E4E6EB".into());
                pen.rect([x + gap / 2., y + gap / 2., cw - gap, ch - gap], &fill);
                let label = v.map(display).unwrap_or_else(|| "—".into());
                if t.params["values"] == true && ch > 1.22 * u && cw > (width(&label) + 0.55) * u {
                    let light = |i| u8::from_str_radix(&fill[i..i + 2], 16).unwrap() as usize;
                    let shade = if light(1) * 30 + light(3) * 59 + light(5) * 11 < 14400 {
                        "#FFFFFF"
                    } else {
                        "#172942"
                    };
                    let old = std::mem::replace(&mut pen.ink, shade.into());
                    pen.label(
                        x + cw / 2.,
                        y + ch / 2. + 0.29 * u,
                        &label,
                        "middle",
                        0.88,
                        cw,
                    );
                    pen.ink = old;
                }
            }
        }
        if t.params["legend"] == true {
            let w = self.w * 0.46;
            let x = self.l + (self.w - w) / 2.;
            let y = self.t + self.h + 2.6 * u;
            for i in 0..64 {
                pen.rect(
                    [x + w * i as f64 / 64., y, w / 64. + 0.02, u * 0.85],
                    &color(if t.low < t.high { i as f64 / 63. } else { 0.5 }),
                );
            }
            pen.label(
                x - 0.6 * u,
                y + 0.78 * u,
                &display(t.low),
                "end",
                0.9,
                self.w * 0.23,
            );
            pen.label(
                x + w + 0.6 * u,
                y + 0.78 * u,
                &display(t.high),
                "start",
                0.9,
                self.w * 0.23,
            );
        }
    }
}

// Plot a labelled offset for tight ranges. Subtract before computing the
// step so that adjacent ticks are still distinct at a large absolute value.
fn offset_label(label: &str, axis: &str, lo: f64, hi: f64) -> (String, f64) {
    if hi <= lo || hi - lo >= lo.abs().max(hi.abs()) * 0.01 {
        return (label.into(), 0.);
    }
    // Keep ordinary years and other exact ticks in their familiar form.
    let ticks = Axis::new(lo, hi).ticks;
    if ticks
        .windows(2)
        .all(|pair| display(pair[0]) != display(pair[1]))
        && ticks.iter().all(|&v| {
            let s = display(v);
            s.len() <= 9
                && s.parse::<f64>()
                    .is_ok_and(|x| (x - v).abs() <= (hi - lo) * 1e-8)
        })
    {
        return (label.into(), 0.);
    }
    let base = if lo.abs() < hi.abs() { lo } else { hi };
    let v = base.abs();
    let amount = if (1e-5..1e14).contains(&v) {
        v.to_string()
    } else {
        format!("{v:e}")
    };
    let sign = if base < 0. { "+" } else { "−" };
    let suffix = if label.is_empty() {
        String::new()
    } else {
        format!("   ·   {label}")
    };
    (format!("{axis} {sign} {amount}{suffix}"), base)
}

pub fn parts(n: &V) -> Result<V> {
    let mut t = Table::parse(&n["params"])?;
    let p = t.params;
    let style = &n["overrides"];
    let (x, y, w, h) = {
        let [x, y, w, h] = frame(n);
        (x, y, w, h)
    };
    ensure(w >= 5. && h >= 5., "数据图表尺寸不得小于 5 mm")?;
    let u = (style["size"].as_f64().unwrap_or(8.) * PT).clamp(0.1, (w / 34.).min(h / 19.));
    let palette = match text(&p["palette"]) {
        "contrast" => &CONTRAST,
        "mono" => &MONO,
        _ => &OCEAN,
    };
    let accent = style["accent"]
        .as_str()
        .filter(|_| color(&style["accent"]))
        .unwrap_or(palette[0]);
    let mut pen = Pen {
        parts: vec![],
        ink: style["ink"].as_str().unwrap_or(INK).into(),
        u,
        palette,
        accent: accent.into(),
    };
    let kind = text(&p["kind"]);
    let (ylabel, offset) = offset_label(
        text(&p["yLabel"]),
        if kind == "heat" { "Z" } else { "Y" },
        t.low,
        t.high,
    );
    if offset != 0. {
        for col in &mut t.columns {
            for v in col.values.iter_mut().flatten() {
                *v -= offset;
            }
        }
        t.low -= offset;
        t.high -= offset;
    }
    let mut xlabel = text(&p["xLabel"]).to_owned();
    if t.numeric && matches!(kind, "line" | "scatter") {
        let low = t.x.iter().flatten().copied().fold(f64::INFINITY, f64::min);
        let high =
            t.x.iter()
                .flatten()
                .copied()
                .fold(f64::NEG_INFINITY, f64::max);
        let (label, delta) = offset_label(&xlabel, "X", low, high);
        xlabel = label;
        for v in t.x.iter_mut().flatten() {
            *v -= delta;
        }
    }
    let left = if kind == "heat" { 8.8 } else { 7.1 };
    let right = if kind == "heat" { 1.5 } else { 3.6 };
    let mut top = y + u * 1.4;
    if !text(&p["title"]).is_empty() {
        pen.label(
            x + w / 2.,
            top + 0.24 * u,
            text(&p["title"]),
            "middle",
            1.26,
            w - 2. * u,
        );
        top += u * 1.95;
    }
    if !ylabel.is_empty() {
        pen.label(
            x + left * u,
            top,
            &ylabel,
            "start",
            0.96,
            w - (left + right) * u,
        );
        top += 1.5 * u;
    }
    if p["legend"] == true && matches!(kind, "line" | "scatter") {
        let per_row = ((w / u / 10.).floor() as usize)
            .clamp(2, 5)
            .min(t.columns.len());
        let rows = t.columns.len().div_ceil(per_row);
        let slot = ((w - 3. * u) / per_row as f64).min(14. * u);
        for (i, col) in t.columns.iter().enumerate() {
            let cy = top + (i / per_row) as f64 * u * 1.4;
            let cx = x + (w - slot * per_row as f64) / 2. + slot * (i % per_row) as f64;
            let color = pen.color(i);
            if kind == "line" {
                pen.line([cx, cy], [cx + 2. * u, cy], &color, 0.15);
            }
            if kind == "scatter" || p["markers"] == true {
                pen.point(cx + u, cy, &color, kind == "line");
            }
            pen.label(
                cx + u * 2.5,
                cy + u * 0.3,
                &col.name,
                "start",
                0.9,
                slot - 3. * u,
            );
        }
        top += u * (rows as f64 * 1.4 + 0.42);
    }
    let baseline = if xlabel.is_empty() { 0. } else { 1.8 };
    let bottom = if kind == "heat" && p["legend"] == true {
        4.45
    } else {
        2.75
    };
    let plot = Plot {
        l: x + left * u,
        t: top,
        w: w - (left + right) * u,
        h: y + h - top - (baseline + bottom) * u,
    };
    if baseline > 0. {
        pen.label(
            plot.l + plot.w / 2.,
            y + h - u * 0.55,
            &xlabel,
            "middle",
            0.99,
            plot.w,
        );
    }
    if kind == "heat" {
        plot.heat(&mut pen, &t);
    } else {
        let range = Axis::new(t.low, t.high);
        plot.axis(&mut pen, &range);
        if kind == "box" {
            plot.boxes(&mut pen, &t, &range)
        } else {
            plot.curves(&mut pen, &t, &range)
        }
    }
    for part in &mut pen.parts {
        part["id"] = n["id"].clone();
    }
    drawing::pen(&mut pen.parts, style)?;
    Ok(V::Array(pen.parts))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn specimen(kind: &str) -> V {
        let chart = get("core.chart").unwrap();
        make_node(chart,&json!([4,4]),&json!({"kind":kind,"data":[["time","value"],["1","1"],["2","2"],["4",""],["5","3"],["9","4"],["12","110"]],"legend":false}),"plot","b1").unwrap()
    }
    #[test]
    fn single_series_and_date_labels_keep_data_order() {
        let mut n = specimen("line");
        n["params"]["x"] = V::Null;
        n["params"]["series"] = json!([0]);
        n["params"]["data"] = json!([["Temperature"], ["3.5"], ["#N/A"], ["0"], ["-5.5"]]);
        let s = statistics(&n["params"]).unwrap();
        assert_eq!(s["missing"], 1);
        assert_eq!(s["min"], -5.5);
        assert!(parts(&n).is_ok());
        assert_eq!(offset_label("Year", "X", 2021., 2023.), ("Year".into(), 0.));
        n["params"]["data"][3][0] = "#DIV/0!".into();
        assert!(parts(&n).is_err());
    }
    #[test]
    fn narrow_ranges_preserve_variation_and_label_offsets() {
        let mut n = specimen("scatter");
        n["params"]["data"] = json!([
            ["A", "B"],
            ["200000001", "-10000001"],
            ["200000002", "-10000002"]
        ]);
        let output = parts(&n).unwrap();
        let labels: Vec<_> = array(&output).iter().map(|p| text(&p["text"])).collect();
        assert!(labels.iter().any(|s| s.contains("X − 200000001")));
        assert!(labels.iter().any(|s| s.contains("Y + 10000001")));
        assert!(labels.contains(&"0.2") && labels.contains(&"-0.2"));
        assert_eq!(n["params"]["data"][2][1], "-10000002");
    }
    #[test]
    fn quantiles_whiskers_outliers_and_missing_values() {
        let mut n = specimen("box");
        let result = statistics(&n["params"]).unwrap();
        assert_eq!(result["missing"], 1);
        assert_eq!(
            result["groups"][0],
            json!({"name":"value","n":5,"lower":1.,"q1":2.,"median":3.,"q3":4.,"upper":4.,"outliers":1})
        );
        n["params"]["data"] = json!([["X", "Y"], ["a", "1"], ["b", "2"], ["c", "3"], ["d", "4"]]);
        let result = statistics(&n["params"]).unwrap();
        assert_eq!(result["groups"][0]["q1"], 1.75);
        assert_eq!(result["groups"][0]["q3"], 3.25);
        assert_eq!(result["groups"][0]["median"], 2.5);
    }
    #[test]
    fn scatter_uses_numeric_x_lines_break_and_null_heat_cells_are_neutral() {
        let art = parts(&specimen("line")).unwrap();
        let line = array(&art)
            .iter()
            .find(|p| p["kind"] == "path" && p["stroke"] == OCEAN[0])
            .unwrap();
        assert_eq!(text(&line["d"]).matches('M').count(), 2);
        let art = parts(&specimen("scatter")).unwrap();
        let dots: Vec<_> = array(&art)
            .iter()
            .filter(|p| p["kind"] == "ellipse")
            .collect();
        assert_eq!(dots.len(), 5);
        let dx = |i: usize| real(&dots[i + 1]["x"]) - real(&dots[i]["x"]);
        assert!((dx(1) - 3. * dx(0)).abs() < 0.01);
        let art = parts(&specimen("heat")).unwrap();
        let tiles: Vec<_> = array(&art).iter().filter(|p| p["kind"] == "rect").collect();
        assert_eq!(tiles.len(), 6);
        assert_eq!(tiles[2]["fill"], "#E4E6EB");
        assert_ne!(tiles[0]["fill"], tiles[5]["fill"]);
    }
    #[test]
    fn invalid_tables_and_stale_mappings_fail_before_drawing() {
        let mut n = specimen("scatter");
        for bad in [
            json!([["A", "B"], ["cat", "3"]]),
            json!([["A", "B"], ["3", "NaN"]]),
            json!([["A", "B"], ["3", "-inf"]]),
            json!([["A", "B"], ["3"]]),
        ] {
            n["params"]["data"] = bad;
            assert!(validate(&n).is_err());
        }
        for bad in [json!([1, 1]), json!([99]), json!([]), json!(["a"])] {
            let mut p = specimen("line");
            p["params"]["series"] = bad;
            assert!(validate(&p).is_err());
        }
        for kind in ["line", "box", "heat", "scatter"] {
            let mut p = specimen(kind);
            p["params"]["data"] = json!([["time", "value"], ["2", "0"], ["2", "0"]]);
            let v = parts(&p).unwrap();
            assert!(!v.to_string().contains("NaN"));
            for leaf in array(&v) {
                assert_eq!(leaf["id"], "plot");
            }
        }
    }
}

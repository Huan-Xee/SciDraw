//! Viewport, grid rendering and ruler ticks. The DOM only measures its
//! available area and applies the computed positions and vector markup.
use super::*;
use std::fmt::Write;

fn grid(board: &V, unit: f64, mut pitch: f64) -> Result<V> {
    let (w, h) = (num(&board["widthMm"]), num(&board["heightMm"]));
    if !(0.1..=45.).contains(&unit) || !(0.5..=20.).contains(&pitch) || w > 5000. || h > 5000. {
        return Err(invalid("网格参数无效"));
    }
    while pitch * unit < 4. {
        pitch *= 2.
    }
    let mut paths = [String::new(), String::new()];
    for (horizontal, limit) in [(false, w), (true, h)] {
        let mut i = 1;
        while f64::from(i) * pitch < limit {
            let p = f64::from(i) * pitch * unit;
            let s = &mut paths[usize::from(i % 5 == 0)];
            if horizontal {
                write!(s, "M0 {p:.3}H{}", w * unit).unwrap()
            } else {
                write!(s, "M{p:.3} 0V{}", h * unit).unwrap()
            }
            i += 1;
        }
    }
    Ok(format!(r##"<svg width="100%" height="100%" stroke="#416594" fill="none"><path d="{}" stroke-opacity=".10"/><path d="{}" stroke-opacity=".19"/></svg>"##,paths[0],paths[1]).into())
}

fn ticks(horizontal: bool, origin: f64, length: f64, mm: f64, unit: f64) -> Result<V> {
    if !(0.1..=45.).contains(&unit) || length > 100000. || origin.abs() > 1e8 {
        return Err(invalid("标尺参数无效"));
    }
    let base = 10f64.powi((36. / unit).log10().floor() as i32);
    let major = [1., 2., 5., 10.]
        .into_iter()
        .find(|n| n * base * unit >= 36.)
        .unwrap_or(10.)
        * base;
    let count = if major * unit >= 42. { 10 } else { 5 };
    let spacing = major * unit / f64::from(count);
    let mut marks = String::new();
    let mut labels = String::new();
    for i in (-origin / spacing).ceil() as i32..=((length - origin) / spacing).floor() as i32 {
        let p = origin + f64::from(i) * spacing;
        let line = if i % count == 0 {
            10
        } else if (2 * i) % count == 0 {
            7
        } else {
            4
        };
        if horizontal {
            write!(marks, "M{p} 24v-{line}").unwrap()
        } else {
            write!(marks, "M24 {p}h-{line}").unwrap()
        }
        if i % count != 0 {
            continue;
        }
        let label = round(f64::from(i) * major / f64::from(count));
        let at = if horizontal {
            format!(r#"x="{p}" y="11""#)
        } else {
            format!(r#"transform="translate(11 {p}) rotate(-90)""#)
        };
        let opacity = if label < 0. || label > mm { 0.55 } else { 1. };
        write!(
            labels,
            r#"<text {at} data-mm="{label}" opacity="{opacity}">{label}</text>"#
        )
        .unwrap();
    }
    Ok(
        format!(r#"<path d="{marks}" stroke="currentColor" opacity=".65" fill="none" />{labels}"#)
            .into(),
    )
}

pub(super) fn invoke(tag: &str, args: &V) -> Result<V> {
    let n = |i: usize| num(&args[i]);
    let board = &args[0];
    let (w, h) = (num(&board["widthMm"]), num(&board["heightMm"]));
    Ok(match tag {
        "grid" => return grid(board, n(1), n(2)),
        "ticks" => return ticks(args[0] == true, n(1), n(2), n(3), n(4)),
        "highlight" => json!([
            n(2) + num(&board["x"]) * n(1),
            num(&board["w"]) * n(1),
            n(3) + num(&board["y"]) * n(1),
            num(&board["h"]) * n(1)
        ]),
        "origin" => json!([n(0) - n(2), n(1) - n(3)]),
        "track" => json!([n(0) - n(2) - 24., n(1) - n(3) - 24.]),
        "fit" => ((n(1) - n(3) - 86.) / w)
            .min((n(2) - n(3) - 112.) / h)
            .clamp(0.1, 14.)
            .into(),
        "position" => {
            let (u, desk_w, desk_h, inset, pan) = (n(1), n(2), n(3), n(4), &args[5]);
            let (width, height) = (w * u, h * u);
            json!({"width":width,"height":height,"left":(desk_w+inset-width)/2.+num(&pan[0]),"top":(desk_h+inset-height)/2.+num(&pan[1])+6.})
        }
        "guidePercent" => (n(0) * 100. / n(1).max(0.001)).into(),
        "percent" => ((n(0) * 25.4 / 96. * 100. + 0.5).floor()).into(),
        "pinch" => (n(0) * n(1)).into(),
        "wheel" => (n(0) * (-n(1) * 0.008).exp()).into(),
        "zoom" => {
            let old = n(0).max(0.1);
            let next = match text(&args[1]) {
                "plus" => old * 1.16,
                "minus" => old / 1.16,
                "actual" => 96. / 25.4,
                _ => n(1),
            }
            .clamp(0.1, 45.);
            let pan = |i: usize| {
                let offset = if args[3 + i].is_null() {
                    0.
                } else {
                    n(3 + i) - n(5) / 2. - (n(6 + i) + n(8 + i) / 2. + if i == 1 { 6. } else { 0. })
                };
                offset + (num(&args[2][i]) - offset) * next / old
            };
            json!([next, [pan(0), pan(1)]])
        }
        "pan" => json!([num(&args[0][0]) + n(1), num(&args[0][1]) + n(2)]),
        "region" => {
            let (w, h) = (n(6), n(7));
            if w <= 0. || h <= 0. {
                return Err(invalid("图片尚未就绪"));
            }
            let x = |v: f64| ((v - n(4)) / w).clamp(0., 1.);
            let y = |v: f64| ((v - n(5)) / h).clamp(0., 1.);
            let (x0, y0, x1, y1) = (x(n(0)), y(n(1)), x(n(2)), y(n(3)));
            json!([x0.min(x1), y0.min(y1), (x0 - x1).abs(), (y0 - y1).abs()])
        }
        "pointer" => json!([round((n(0) - n(2)) / n(4)), round((n(1) - n(3)) / n(4))]),
        "drag" => {
            let (x, y) = (n(0) - n(2), n(1) - n(3));
            json!({"ux":x,"uy":y,"started":x.hypot(y)>=2.,"dx":round(x/n(4)),"dy":round(y/n(4))})
        }
        _ => return Err(invalid("未知视口操作")),
    })
}

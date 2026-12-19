//! SVG overlay artwork is specified in screen pixels. Scale back at the group
//! boundary so that guides, handles and text stay readable at all zoom levels.
use super::*;
use std::fmt::Write;

fn badge(x: f64, y: f64, size: f64, width: f64, height: f64) -> String {
    let label = format!(
        "{} mm",
        format!("{size:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
    );
    let w = 12. + label.len() as f64 * 6.3;
    let x = x.min(width - w / 2. - 2.).max(w / 2. + 2.);
    let y = y.min(height - 11.).max(11.);
    format!(
        r##"<g data-gap="{size}" stroke="none"><rect x="{}" y="{}" width="{w}" height="18" rx="4" fill="#D31A75"/><text x="{x}" y="{}" text-anchor="middle" font-size="11" font-weight="500" fill="white">{label}</text></g>"##,
        x - w / 2.,
        y - 9.,
        y + 3.8
    )
}
pub(super) fn guides(guides: &V, b: &V, unit: f64) -> String {
    if array(guides).is_empty() {
        return String::new();
    }
    let mut lines = String::new();
    let mut badges = String::new();
    for g in array(guides) {
        let horizontal = g["axis"] == "x";
        let mut segment = |a: f64, b: f64, c: f64, d: f64, dashed: bool| {
            let (x1, y1, x2, y2) = if horizontal {
                (a, b, c, d)
            } else {
                (b, a, d, c)
            };
            let attr = if dashed {
                r#"stroke-dasharray="5 3""#
            } else {
                ""
            };
            write!(
                lines,
                r#"<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" {attr}/>"#
            )
            .unwrap()
        };
        let (lo, hi) = (num(&g["lo"]) * unit, num(&g["hi"]) * unit);
        if g["kind"] == "align" {
            let at = num(&g["at"]) * unit;
            segment(at, lo - 5., at, hi + 5., g["center"] == true);
            for v in [lo, hi] {
                segment(at - 3., v - 3., at + 3., v + 3., false);
                segment(at - 3., v + 3., at + 3., v - 3., false);
            }
            continue;
        }
        let outside = hi + if horizontal { 40. } else { 82. } < num(&g["extent"]) * unit;
        let (base, dir) = if outside { (hi, 1.) } else { (lo, -1.) };
        let rail = base + dir * 12.;
        let cross = rail + dir * if horizontal { 14. } else { 36. };
        for pair in array(&g["ranges"]) {
            let a = num(&pair[0]) * unit;
            let z = num(&pair[1]) * unit;
            segment(a, rail, z, rail, false);
            for (end, sign) in [(a, 1.), (z, -1.)] {
                segment(end, base + dir * 5., end, rail + dir * 4., false);
                if z - a > 14. {
                    segment(end + 4. * sign, rail - 2.5, end, rail, false);
                    segment(end + 4. * sign, rail + 2.5, end, rail, false);
                }
            }
            let mid = (a + z) / 2.;
            let (x, y) = if horizontal {
                (mid, cross)
            } else {
                (cross, mid)
            };
            badges.push_str(&badge(
                x,
                y,
                num(&g["size"]),
                num(&b["widthMm"]) * unit,
                num(&b["heightMm"]) * unit,
            ));
        }
    }
    format!(
        r##"<g id="snap-guides" aria-hidden="true" transform="scale({})" fill="none" stroke="#D31A75" stroke-width="1.15">{lines}{badges}</g>"##,
        1. / unit
    )
}
pub(super) fn invoke(tag: &str, args: &V) -> Result<V> {
    let v = &args[0];
    let u = num(&args[1]).max(0.1);
    Ok(match tag{
        "guides"=>guides(v,&args[2],u),
        "grid"=>{
            let axes=array(v);
            if axes.is_empty(){return Ok("".into())}
            let mut path=String::new();
            if axes.iter().any(|x|x=="x"){path.push_str("M0 -11V11")}
            if axes.iter().any(|x|x=="y"){path.push_str("M-11 0H11")}
            format!(r##"<g id="grid-marker" aria-hidden="true" transform="translate({} {}) scale({})" stroke="#1764DA" stroke-width="1.5"><path d="{path}"/><circle r="3.1" fill="white"/></g>"##,num(&args[2]),num(&args[3]),1./u)
        }
        "placement"=>format!(r##"<rect id="placement" aria-hidden="true" x="{}" y="{}" width="{}" height="{}" stroke="#2864E5" stroke-width="{}" stroke-dasharray="{} {}" fill="#2864E5" fill-opacity=".08"/>"##,num(&v["x"]),num(&v["y"]),num(&v["w"]),num(&v["h"]),1.5/u,5./u,3./u),
        "box"=>format!(r##"<rect id="marquee" x="{}" y="{}" width="{}" height="{}" fill="#326DED" fill-opacity=".08" stroke="#326DED" stroke-width="{}"/>"##,num(&v["x"]),num(&v["y"]),num(&v["width"]),num(&v["height"]),1./u),
        _=>return Err(invalid("未知辅助图层"))
    }.into())
}

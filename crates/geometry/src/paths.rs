//! Transform coordinates without reparsing or approximating curves. Input
//! is restricted to absolute library paths or the validated snapshot subset.
use super::*;
use std::fmt::Write;
pub(crate) fn transform(d: &str, x: f64, y: f64, sx: f64, sy: f64) -> Result<String> {
    let b = d.as_bytes();
    let mut out = String::with_capacity(d.len());
    let mut i = 0;
    let mut axis = 0;
    while i < b.len() {
        let c = b[i];
        if b"MLHVCQZ ,".contains(&c) {
            match c {
                b'H' => axis = 2,
                b'V' => axis = 3,
                b' ' | b',' => {}
                _ => axis = 0,
            }
            out.push(c as char);
            i += 1;
            continue;
        }
        let start = i;
        if matches!(c, b'-' | b'+') {
            i += 1;
        }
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
            if matches!(b.get(i), Some(b'-' | b'+')) {
                i += 1;
            }
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
        }
        let v: f64 = d[start..i].parse().map_err(|_| invalid("快照路径无效"))?;
        let n = round(if axis % 2 == 0 {
            x + v * sx
        } else {
            y + v * sy
        });
        ensure(n.is_finite() && n.abs() < 1e10, "路径坐标超出限制")?;
        if n == 0. {
            out.push('0')
        } else {
            write!(out, "{n}").unwrap();
        }
        if axis < 2 {
            axis = 1 - axis
        }
    }
    Ok(out)
}

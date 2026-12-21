//! Shared, deterministic board geometry, callable natively and via WebAssembly.
//! Coordinates are millimetres. Text positions use alphabetic baselines.
pub mod chart;
mod components;
mod drawing;
pub mod effects;
mod formula;
mod library;
mod paths;
pub mod photo;
mod routing;
pub mod transform;
mod vector;
pub mod vertices;
pub use components::{catalog, make_node, ports, refresh, validate_params, validate_snapshot};
pub use drawing::{node_parts, scene};
#[cfg(not(target_arch = "wasm32"))]
pub use library::{brush_defaults, stencil_source, thumbnail};
pub use library::{get, items, labels, page};
pub use routing::{board_routes, edge_parts, endpoint, route, EdgeRoute};
use serde_json::{json, Value as V};

pub type Result<T> = std::result::Result<T, V>;
pub const INK: &str = "#253653";
pub const GRAY: &str = "#63748A";
pub const BLUE: &str = "#215B9C";
pub const PALE: &str = "#CEDBE8";
pub const PT: f64 = 25.4 / 72.0;

/// User-defined line widths are physical point sizes. The frame and the
/// override are both already at print size when the scene is constructed.
pub fn stroke_pt(value: &V) -> bool {
    num(value, 0.01, 60.)
}

fn error(code: &str, message: &str) -> V {
    json!({"status":"rejected","committed":false,"code":code,"message":message})
}
fn invalid(message: &str) -> V {
    error("INVALID_INPUT", message)
}
fn ensure(ok: bool, message: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(invalid(message))
    }
}

// JavaScript Math.round rounds ties toward positive infinity, including negative half-ties.
fn nearest(n: f64) -> f64 {
    let low = n.floor();
    if n - low >= 0.5 {
        low + 1.
    } else {
        low
    }
}
pub fn round(n: f64) -> f64 {
    nearest(n * 1000.) / 1000.
}
fn number(n: f64) -> V {
    if n.fract() == 0. && n.abs() < 9007199254740992. {
        V::from(n as i64)
    } else {
        V::from(n)
    }
}
fn text(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}
fn real(v: &V) -> f64 {
    v.as_f64().unwrap_or_default()
}
fn array(v: &V) -> &[V] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn frame(n: &V) -> [f64; 4] {
    let b = &n["frameMm"];
    ["x", "y", "w", "h"].map(|k| real(&b[k]))
}
pub fn string(v: &V, max: usize) -> bool {
    v.as_str()
        .is_some_and(|s| s.encode_utf16().count() <= max && s.bytes().all(|b| b >= 32))
}
pub fn id(v: &V) -> bool {
    v.as_str().is_some_and(|s| {
        s.len() <= 80
            && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
            && !matches!(s, "constructor" | "prototype" | "__proto__")
    })
}
pub fn num(v: &V, min: f64, max: f64) -> bool {
    v.as_f64().is_some_and(|x| x >= min && x <= max)
}
pub fn point(v: &V) -> bool {
    array(v).len() == 2 && array(v).iter().all(|x| num(x, 0., 1000.))
}
pub fn color(v: &V) -> bool {
    v.as_str().is_some_and(|s| {
        s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
    })
}
pub fn keys(v: &V, fields: &str) -> Result<()> {
    let object = v.as_object().ok_or_else(|| invalid("需要对象格式"))?;
    for k in object.keys() {
        if !fields.split(' ').any(|x| x == k) {
            return Err(invalid(&format!("未知字段 {k}")));
        }
    }
    Ok(())
}

/// Frontend adapter. Every operation receives a detached argument array.
/// Mutating operations return a fresh node. The document service calls Rust directly.
pub fn invoke(action: &str, args: V) -> Result<V> {
    let (a, b, c) = (&args[0], &args[1], &args[2]);
    match action.strip_prefix("G.").unwrap_or(action) {
        "tex.prepare" => formula::tex::prepare(a, b, c),
        "tex.operations" => formula::tex::operations(a, b, c),
        "appearance" => Ok(effects::controls(a)),
        "constrained" => Ok(transform::constrained(a).into()),
        "ink" => Ok(INK.into()),
        "blue" => Ok(BLUE.into()),
        "pale" => Ok(PALE.into()),
        "pt" => Ok(PT.into()),
        "round" => Ok(number(round(real(a)))),
        "clone" => Ok(a.clone()),
        "id" => Ok(id(a).into()),
        "color" => Ok(color(a).into()),
        "point" => Ok(point(a).into()),
        "obj" => Ok(a.is_object().into()),
        "array" => Ok(a.is_array().into()),
        "num" => Ok(num(a, real(b), c.as_f64().unwrap_or(1000.)).into()),
        "str" => Ok(string(a, b.as_u64().unwrap_or(200) as usize).into()),
        "keys" => keys(a, text(b)).map(|_| V::Null),
        "catalog" => catalog(a),
        "ports" => ports(a),
        "endpoint" => endpoint(a, text(b), text(c)),
        "validateParams" => validate_params(a, (!b.is_null()).then_some(b)).map(|_| V::Null),
        "validateSnapshot" => validate_snapshot(a).map(|_| V::Null),
        "makeNode" => make_node(a, b, c, text(&args[3]), text(&args[4])),
        "refresh" => {
            let mut node = a.clone();
            refresh(&mut node, b)?;
            Ok(node)
        }
        "nodeParts" => node_parts(a),
        "scene" => scene(a),
        "route" => route(a, b),
        "edgeParts" => edge_parts(a, b),
        "inside" => {
            let x = real(&a[0]);
            let y = real(&a[1]);
            let bx = real(&b["x"]);
            let by = real(&b["y"]);
            Ok((x > bx && x < bx + real(&b["w"]) && y > by && y < by + real(&b["h"])).into())
        }
        #[cfg(target_arch = "wasm32")]
        "ShapeLibrary.sync" => library::sync(a),
        #[cfg(target_arch = "wasm32")]
        "ShapeLibrary.groups" => Ok(library::groups()),
        #[cfg(target_arch = "wasm32")]
        "ShapeLibrary.cards" => library::cards(a),
        #[cfg(target_arch = "wasm32")]
        "ShapeLibrary.commonLabels" => Ok(library::common_labels()),
        #[cfg(target_arch = "wasm32")]
        "ShapeLibrary.ranks" => Ok(library::ranks(a)),
        "ShapeLibrary.labels" => Ok(library::labels(a.as_u64().unwrap_or(0) as usize)),
        "ShapeLibrary.items" => {
            let offset = a.as_u64().unwrap_or(0) as usize;
            let limit = b.as_u64().unwrap_or(u64::MAX) as usize;
            Ok(V::Array(library::page(offset, limit)))
        }
        "ShapeLibrary.get" => Ok(get(text(a)).cloned().unwrap_or_default()),
        "ShapeLibrary.thumb" => library::thumb(text(a)).map(V::from),
        "ShapeLibrary.parts" => library::parts(a),
        _ => Err(invalid("未知几何计算")),
    }
}

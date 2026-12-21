//! SVG assembly for the editor. Shapes come from the same Rust primitives used
//! for export. Only validated solid colours, numbers and escaped text enter
//! attributes. Interaction handles are appended after all document objects.
use super::*;
use scidraw_geometry as g;
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};

pub(super) fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn paint(v: &V) -> &str {
    if g::color(v) {
        text(v)
    } else {
        "none"
    }
}
fn primitive(out: &mut String, p: &V, gradient: Option<&str>) {
    let (x, y, w, h) = (num(&p["x"]), num(&p["y"]), num(&p["w"]), num(&p["h"]));
    let kind = text(&p["kind"]);
    match kind {
        "image" => {
            let key = text(&p["key"]);
            if key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
                let [a, b, c, d] = [0, 1, 2, 3].map(|i| num(&p["crop"][i]));
                write!(out,r#"<svg x="{x}" y="{y}" width="{w}" height="{h}" viewBox="{a} {b} {c} {d}" preserveAspectRatio="none" overflow="hidden"><image data-photo="{key}" href="scidraw-photo:{key}" width="1" height="1" preserveAspectRatio="none"/></svg>"#).unwrap();
            }
            return;
        }
        "path" => write!(out, r#"<path d="{}""#, escape(text(&p["d"]))).unwrap(),
        "text" => {
            let size = num(&p["size"]);
            let weight = p["weight"].as_f64().unwrap_or(400.);
            let style = if p["italic"] == true {
                "italic"
            } else {
                "normal"
            };
            let anchor = match text(&p["anchor"]) {
                v @ ("middle" | "end") => v,
                _ => "start",
            };
            write!(out,r#"<text x="{x}" y="{y}" font-size="{size}" font-weight="{weight}" font-style="{style}" text-anchor="{anchor}""#).unwrap();
        }
        "ellipse" => write!(
            out,
            r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}""#,
            x + w / 2.,
            y + h / 2.,
            w / 2.,
            h / 2.
        )
        .unwrap(),
        _ => write!(
            out,
            r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{}""#,
            num(&p["r"])
        )
        .unwrap(),
    }
    write!(
        out,
        r#" fill="{}" stroke="{}" stroke-width="{}""#,
        gradient.unwrap_or_else(|| paint(&p["fill"])),
        paint(&p["stroke"]),
        p["sw"].as_f64().unwrap_or(0.25)
    )
    .unwrap();
    if kind == "text" {
        write!(out, ">{}</text>", escape(text(&p["text"]))).unwrap()
    } else {
        out.push_str("/>")
    }
}
fn transform(out: &mut String, [a, b, c, d, e, f]: g::transform::Matrix) {
    write!(out, r#"<g transform="matrix({a} {b} {c} {d} {e} {f})">"#).unwrap();
}
fn gradient(out: &mut String, p: &V, defs: &mut HashSet<u64>) -> Option<String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let value = p.get("gradient")?;
    let axis = &value["axis"];
    if !g::color(&value["end"]) || !g::color(&p["fill"]) || array(axis).len() != 4 {
        return None;
    }
    let (first, second) = (text(&p["fill"]), text(&value["end"]));
    let mut hash = DefaultHasher::new();
    (text(&p["id"]), first, second).hash(&mut hash);
    let [x, y, u, v] = [0, 1, 2, 3].map(|i| {
        let z = num(&axis[i]);
        z.to_bits().hash(&mut hash);
        z
    });
    let id = hash.finish();
    if defs.insert(id) {
        write!(out,r#"<defs><linearGradient id="linear-{id:x}" gradientUnits="userSpaceOnUse" x1="{x}" y1="{y}" x2="{u}" y2="{v}"><stop stop-color="{first}" offset="0"/><stop stop-color="{second}" offset="1"/></linearGradient></defs>"#).unwrap();
    }
    Some(format!("url(#linear-{id:x})"))
}
pub(super) fn primitives(out: &mut String, parts: &V) {
    let mut defs = HashSet::new();
    for node in array(parts).chunk_by(|a, b| a["id"] == b["id"]) {
        let opacity = node[0]["opacity"].as_f64().unwrap_or(1.);
        if opacity < 1. {
            write!(out, r#"<g opacity="{opacity}">"#).unwrap();
        }
        for layer in node.chunk_by(|a, b| a["shadowOpacity"] == b["shadowOpacity"]) {
            let shade = layer[0]["shadowOpacity"].as_f64();
            if let Some(alpha) = shade {
                write!(out, r#"<g pointer-events="none" opacity="{alpha}">"#).unwrap();
            }
            let m = &layer[0]["matrix"];
            let transformed = array(m).len() == 6;
            if transformed {
                transform(out, [0, 1, 2, 3, 4, 5].map(|i| num(&m[i])));
            }
            for part in layer {
                let fill = gradient(out, part, &mut defs);
                primitive(out, part, fill.as_deref());
            }
            if transformed {
                out.push_str("</g>");
            }
            if shade.is_some() {
                out.push_str("</g>");
            }
        }
        if opacity < 1. {
            out.push_str("</g>");
        }
    }
}

// Per-WebView labels are separate from document data and never enter exports.
// Escape once when the UI language changes, including labels in SVG titles.
struct Labels {
    preview: String,
    edge: String,
    connect: String,
    mismatch: String,
}
impl Labels {
    fn from_ui(input: &V) -> Self {
        let label = |key: &str, fallback: &str| escape(input[key].as_str().unwrap_or(fallback));
        Self {
            preview: label("preview", "图稿预览"),
            edge: label("edge", "端口连线"),
            connect: label("connect", "可连接"),
            mismatch: label("mismatch", "方向不匹配"),
        }
    }
}
thread_local! {
    static LABELS: std::cell::RefCell<Labels> = std::cell::RefCell::new(Labels::from_ui(&V::Null));
}

fn candidate(doc: &V) -> Result<V> {
    let scene = g::scene(doc)?;
    let mut html = format!(
        r#"<svg aria-label="{}" style="background:white;width:100%;max-height:235px;border:1px solid #dde3ec;margin-top:6px;font-family:Helvetica Neue,PingFang SC,sans-serif" viewBox="0 0 {} {}" stroke-linejoin="round">"#,
        LABELS.with_borrow(|l| l.preview.clone()),
        num(&scene["width"]),
        num(&scene["height"])
    );
    primitives(&mut html, &scene["parts"]);
    html.push_str("</svg>");
    Ok(html.into())
}

fn thumb(c: &V) -> Result<V> {
    let ty = text(&c["type"]);
    if g::get(ty).is_some() {
        return g::invoke("ShapeLibrary.thumb", json!([ty]));
    }
    if let Some(parts) = c["definition"].get("parts") {
        let size = &c["sizeMm"];
        let mut out = format!(
            r#"<svg viewBox="-4 -2 {} {}">"#,
            num(&size[0]) + 8.,
            num(&size[1]) + 4.
        );
        primitives(&mut out, parts);
        out.push_str("</svg>");
        return Ok(out.into());
    }
    let k = ty.split('.').nth(1).unwrap_or_default();
    let a = "#4770AF";
    let b = "#D7E4FA";
    let mut out = String::from(r#"<svg viewBox="0 0 51 34">"#);
    if k == "matrix" {
        for i in 0..3 {
            let fill = if i == 2 { "#eaf2ff" } else { b };
            write!(out,r#"<g transform="translate({},{})"><rect width="25" height="21" rx="1" fill="{fill}" stroke="{a}"/>"#,7+i*4,10-i*4).unwrap();
            if i == 2 {
                write!(
                    out,
                    r#"<path d="M8 0V21M17 0V21M0 7H25M0 14H25" stroke="{a}" stroke-width=".8"/>"#
                )
                .unwrap();
            }
            out.push_str("</g>");
        }
    } else if k == "strip" || (c["kind"] == "component" && c["definition"].is_object()) {
        for i in 0..10 {
            let fill = if i < 6 { "#acbede" } else { a };
            write!(
                out,
                r#"<rect x="{}" y="10" width="4" height="14" rx=".5" fill="{fill}"/>"#,
                1 + i * 5
            )
            .unwrap();
        }
        write!(
            out,
            r#"<path d="M31 8V5H50V8M1 26V29H50V26" stroke="{a}" fill="none"/>"#
        )
        .unwrap();
    } else if c["kind"] == "template" {
        write!(out,r#"<path d="M7 8H25V17H44M7 26H25V17" fill="none" stroke="{a}"/><rect x="1" y="3" width="15" height="10" rx="2" fill="{b}" stroke="{a}"/><rect x="1" y="21" width="15" height="10" rx="2" fill="{b}" stroke="{a}"/><rect x="32" y="12" width="15" height="10" rx="2" fill="{b}" stroke="{a}"/>"#).unwrap();
    } else {
        match k{
            "block"=>write!(out,r#"<path d="M2 17H49" stroke="{a}"/><rect x="9" y="6" width="33" height="22" rx="3" stroke="{a}" fill="{b}"/><path d="M17 15H34M20 19H31" stroke="{a}"/>"#).unwrap(),
            "operator"=>out.push_str(r##"<circle cx="25" cy="17" r="13" fill="#DBEFEA" stroke="#388573"/><path d="M19 17H31M25 11V23" stroke="#388573" stroke-width="1.7"/>"##),
            "text"|"math"=>{
                let (style,sample)=if k=="text"{("normal","Aa")}else{("italic","ƒx")};
                write!(out,r#"<text x="25" y="25" font-size="25" fill="{a}" text-anchor="middle" font-family="Georgia" font-style="{style}">{sample}</text>"#).unwrap();
            }
            "ellipse"=>write!(out,r#"<ellipse cx="25" cy="17" rx="17" ry="12" fill="{b}" stroke="{a}"/>"#).unwrap(),
            _=>write!(out,r#"<rect x="9" y="6" width="33" height="22" fill="{b}" stroke="{a}"/>"#).unwrap(),
        }
    }
    out.push_str("</svg>");
    Ok(out.into())
}

pub(super) fn zoom(unit: f64) -> Result<f64> {
    if unit <= 0. || !unit.recip().is_finite() {
        return Err(invalid("画布比例无效"));
    }
    Ok(1. / unit)
}

pub(super) fn edge_svg(
    out: &mut String,
    edge: &V,
    route: &g::EdgeRoute,
    selected: bool,
    zoom: f64,
) {
    let id = escape(text(&edge["id"]));
    let mut parts = route.parts(edge);
    let stroke = num(&parts[0]["sw"]);
    let path = escape(text(&parts[0]["d"]));
    if selected {
        if edge.get("color").is_some() || edge.get("strokePt").is_some() {
            // Show the applied colour even while a painted link is selected.
            // This highlight belongs only to the interactive canvas.
            write!(out,r##"<path d="{path}" fill="none" stroke="#2765EC" stroke-opacity=".36" stroke-width="{}" pointer-events="none"/>"##,stroke+4.*zoom).unwrap();
        } else {
            parts[0]["stroke"] = "#2765EC".into();
            parts[1]["fill"] = "#2765EC".into();
        }
    }
    primitives(out, &parts);
    let hit = (13. * zoom).max(stroke + 4. * zoom);
    LABELS.with_borrow(|l| {
        write!(out,r#"<path class="edge" data-id="{id}" d="{path}" fill="none" stroke="transparent" stroke-width="{hit}" aria-label="{}"/>"#,l.edge).unwrap();
    });
}

pub(super) fn edge_handles(handles: &mut String, edge: &V, route: &g::EdgeRoute, zoom: f64) {
    let h = 4. * zoom;
    let hit = format!(r#"data-id="{}""#, escape(text(&edge["id"])));
    let mut knob = |[x, y]: [f64; 2], key: &str, attrs: &str| {
        write!(handles,r##"<circle class="knob" {key} {attrs} cx="{x}" cy="{y}" r="{h}" stroke="#2765EC" stroke-width="{}" fill="white"/>"##,1.5*zoom).unwrap();
    };
    for point in route.endpoints() {
        knob(point, "", "");
    }
    for (i, point) in array(&edge["points"]).iter().enumerate() {
        knob(
            [num(&point[0]), num(&point[1])],
            &hit,
            &format!(r#"data-point="{i}""#),
        );
    }
}

pub(super) fn node_svg(out: &mut String, n: &V) -> Result<()> {
    let f = &n["frameMm"];
    let (x, y, w, height) = (num(&f["x"]), num(&f["y"]), num(&f["w"]), num(&f["h"]));
    let matrix = g::transform::matrix(n);
    if matrix != g::transform::IDENTITY {
        transform(out, matrix);
    }
    write!(
        out,
        r#"<rect x="{x}" y="{y}" width="{w}" height="{height}" fill="transparent"/>"#
    )
    .unwrap();
    if matrix != g::transform::IDENTITY {
        out.push_str("</g>");
    }
    primitives(out, &g::node_parts(n)?);
    Ok(())
}

/// Keep interactive targets round and screen-sized even when the page
/// content is reflected or sheared. The stem follows the shape's upper edge.
fn design_handles(out: &mut String, n: &V, z: f64, hit: &str) {
    use g::transform::{apply, matrix};
    let m = matrix(n);
    let alignment::Rect { x, y, w, h } = alignment::Rect::from(&n["frameMm"]);
    let (cx, cy) = (x + w / 2., y + h / 2.);
    let pad = 3. * z;
    let [u, v] = apply(m, [cx, y - pad]);
    let [px, py] = apply(m, [cx, y - pad - 24. * z / m[2].hypot(m[3])]);
    write!(out,r##"<path d="M {u} {v} L {px} {py}" stroke="#286BEB" stroke-width="{z}" pointer-events="none"/><g transform="translate({px} {py}) scale({z})"><circle {hit} data-rotate="" r="8.3" fill="#286BEB" stroke="#fff" stroke-width="1.3" style="cursor:grab"/><path d="M 3.7 -1.3 A 4 4 0 1 0 3.6 1.7 M 3.9 -4 V -1 L .9 -1" fill="none" stroke="#fff" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" pointer-events="none"/></g>"##).unwrap();
    if n.get("snapshot").is_some() {
        return;
    }
    for (side, x, y, cursor, room) in [
        ("0m", x - pad, cy, "ew", h),
        ("1m", x + w + pad, cy, "ew", h),
        ("m0", cx, y - pad, "ns", w),
        ("m1", cx, y + h + pad, "ns", w),
    ] {
        if room < 20. * z {
            continue;
        }
        let [u, v] = apply(m, [x, y]);
        write!(out,r##"<circle {hit} data-resize="{side}" cx="{u}" cy="{v}" r="{}" fill="white" stroke="#286BEB" stroke-width="{}" style="cursor:{cursor}-resize"/>"##,3.4*z,1.25*z).unwrap();
    }
    if w > 68. * z {
        let [u, v] = apply(m, [x + w * 0.25, y - pad]);
        write!(out,r##"<path {hit} data-skew="" transform="translate({u} {v}) scale({z})" d="M 0 -5 L 5 0 L 0 5 L -5 0 Z" fill="#FFB335" stroke="#905500" stroke-width="1" style="cursor:ew-resize"/>"##).unwrap();
    }
}

pub(super) fn node_handles(
    handles: &mut String,
    n: &V,
    selected: bool,
    single: bool,
    zoom: f64,
    active: bool,
    from: &V,
) -> Result<()> {
    if !selected && !active {
        return Ok(());
    }
    let h = 4. * zoom;
    let f = &n["frameMm"];
    let (x, y, w, height) = (num(&f["x"]), num(&f["y"]), num(&f["w"]), num(&f["h"]));
    let hit = format!(r#"data-id="{}""#, escape(text(&n["id"])));
    let locked = n["locks"]["position"] == true;
    if selected && !active {
        let m = g::transform::matrix(n);
        let pad = 3. * zoom;
        let dash = if locked {
            r#"stroke-dasharray="1 1""#
        } else {
            ""
        };
        if m != g::transform::IDENTITY {
            transform(handles, m);
        }
        write!(handles,r##"<rect x="{}" y="{}" width="{}" height="{}" fill="none" stroke="#286BEB" stroke-width="{}" pointer-events="none" {dash}/>"##,x-pad,y-pad,w+2.*pad,height+2.*pad,1.3*zoom).unwrap();
        if m != g::transform::IDENTITY {
            handles.push_str("</g>");
        }
        if !locked {
            if single {
                design_handles(handles, n, zoom, &hit);
            }
            for i in 0..2 {
                for j in 0..2 {
                    let handle = if n["snapshot"].is_null() {
                        let cursor = if i == j { "nwse" } else { "nesw" };
                        format!(r#"data-resize="{i}{j}" style="cursor:{cursor}-resize""#)
                    } else {
                        String::new()
                    };
                    let [u, v] = g::transform::apply(
                        m,
                        [
                            x + if i == 1 { w + pad } else { -pad },
                            y + if j == 1 { height + pad } else { -pad },
                        ],
                    );
                    let (px, py) = (u - h * 0.8, v - h * 0.8);
                    write!(handles,r##"<rect {hit} {handle} x="{px}" y="{py}" width="{}" height="{}" rx="{zoom}" fill="#fff" stroke="#286BEB" stroke-width="{}"/>"##,h*1.6,h*1.6,zoom*1.25).unwrap();
                }
            }
        }
    }
    if active {
        for p in array(&g::ports(n)?) {
            let dir = text(&p["direction"]);
            let compatible = if from.is_array() {
                dir != "out" && from[0] != n["id"]
            } else {
                dir != "in"
            };
            let point = g::endpoint(n, text(&p["id"]), dir)?;
            let port = escape(text(&p["id"]));
            LABELS.with_borrow(|l| {
            let (fill, label) = if compatible {
                ("#2A68EE", &l.connect)
            } else {
                ("#BFCBDD", &l.mismatch)
            };
            write!(handles,r#"<circle data-port="{port}" {hit} data-ok="{compatible}" cx="{}" cy="{}" r="{}" fill="{fill}" stroke="white" stroke-width="{}"><title>{port} · {label}</title></circle>"#,num(&point[0]),num(&point[1]),h*1.55,zoom*1.8).unwrap();
            });
        }
    }
    Ok(())
}

// One cache per editor instance, replaced atomically with every mounted SVG.
// Transient drag previews and reference draws never overwrite the live routes.
#[derive(Default)]
struct RoutedLayer {
    stamp: u32,
    links: Vec<(V, g::EdgeRoute)>,
}
thread_local! {
    static ROUTES: std::cell::RefCell<RoutedLayer> = std::cell::RefCell::default();
}
pub(super) fn draw(doc: &V, sel: &V, unit: f64, active: bool, from: &V) -> Result<V> {
    draw_layer(doc, sel, unit, active, from, false)
}
fn draw_layer(doc: &V, sel: &V, unit: f64, active: bool, from: &V, mounted: bool) -> Result<V> {
    let zoom = zoom(unit)?;
    let board = &doc["boards"][0];
    let nodes: HashMap<_, _> = array(&doc["nodes"])
        .iter()
        .map(|n| (text(&n["id"]), n))
        .collect();
    let selected: HashSet<_> = array(sel).iter().map(text).collect();
    let mut html = String::from(r#"<g stroke-linejoin="round">"#);
    let mut handles = String::new();

    let paths = g::board_routes(doc)?;
    for (edge, path) in array(&doc["edges"]).iter().zip(&paths) {
        let id = text(&edge["id"]);
        write!(html, r#"<g data-connector="{}">"#, escape(id)).unwrap();
        edge_svg(&mut html, edge, path, selected.contains(id), zoom);
        html.push_str("</g>");
        if selected.contains(id) {
            edge_handles(&mut handles, edge, path, zoom);
        }
    }
    for key in array(&doc["order"]) {
        let n = nodes
            .get(text(key))
            .ok_or_else(|| invalid("绘制顺序无效"))?;
        let class = if n["locks"]["position"] == true {
            "locked"
        } else {
            ""
        };
        write!(
            html,
            r#"<g data-id="{}" class="{class}" role="img" aria-label="{}">"#,
            escape(text(key)),
            escape(text(&n["name"]))
        )
        .unwrap();
        node_svg(&mut html, n)?;
        html.push_str("</g>");
        node_handles(
            &mut handles,
            n,
            selected.contains(text(key)),
            selected.len() == 1,
            zoom,
            active,
            from,
        )?;
    }
    html.push_str(r#"<g data-grips="">"#);
    html.push_str(&handles);
    html.push_str("</g></g>");
    let mut result = json!({"width":board["widthMm"],"height":board["heightMm"],"bounds":alignment::selection(doc,sel,false)});
    if mounted {
        result["routeToken"] = ROUTES.with_borrow_mut(|saved| {
            saved.stamp = saved.stamp.wrapping_add(1).max(1);
            saved.links = array(&doc["edges"]).iter().cloned().zip(paths).collect();
            saved.stamp.into()
        });
    }
    result["markup"] = html.into();
    Ok(result)
}

// When the underlying drawing hasn't changed, only handles and edge hit
// targets can depend on the selection, tool and scale. For a node-only
// selection the caller supplies selected frames in paint order, no paths.
// A zoom or connector selection reuses the mounted paths by generation.
fn selection(args: &V) -> Result<V> {
    let (doc, sel, previous) = (&args[0], &args[1], &args[5]);
    let unit = num(&args[2]);
    let zoom = zoom(unit)?;
    let active = args[3] == true;
    let selected: HashSet<_> = array(sel).iter().map(text).collect();
    let mut handles = String::new();
    let mut edges = Vec::new();
    if doc.get("routeToken").is_some() || !array(&doc["edges"]).is_empty() {
        let changed_scale = unit != num(&args[6]);
        let before: HashSet<_> = array(previous).iter().map(text).collect();
        let mut paint = |edge: &V, path: &g::EdgeRoute| {
            let id = text(&edge["id"]);
            let chosen = selected.contains(id);
            if changed_scale || chosen != before.contains(id) {
                let mut markup = String::new();
                edge_svg(&mut markup, edge, path, chosen, zoom);
                edges.push((id.to_owned(), markup));
            }
            if chosen {
                edge_handles(&mut handles, edge, path, zoom);
            }
        };
        if let Some(token) = doc.get("routeToken") {
            let current = ROUTES.with_borrow(|saved| {
                if token.as_u64() != Some(saved.stamp as u64) || saved.stamp == 0 {
                    return false;
                }
                for (edge, path) in &saved.links {
                    paint(edge, path);
                }
                true
            });
            if !current {
                return Ok(json!({"expired":true}));
            }
        } else {
            let routes = g::board_routes(doc)?;
            for (edge, path) in array(&doc["edges"]).iter().zip(&routes) {
                paint(edge, path);
            }
        }
    }
    // A sparse payload is already ordered. For full scenes use the same
    // stacking order as draw(), including nested groups and connection ports.
    let mut add = |n: &V| {
        node_handles(
            &mut handles,
            n,
            selected.contains(text(&n["id"])),
            selected.len() == 1,
            zoom,
            active,
            &args[4],
        )
    };
    if doc["order"].is_array() {
        let nodes: HashMap<_, _> = array(&doc["nodes"])
            .iter()
            .map(|n| (text(&n["id"]), n))
            .collect();
        for key in array(&doc["order"]) {
            add(nodes
                .get(text(key))
                .ok_or_else(|| invalid("绘制顺序无效"))?)?;
        }
    } else {
        for n in array(&doc["nodes"]) {
            add(n)?;
        }
    }
    let bounds = alignment::bounds(
        array(&doc["nodes"])
            .iter()
            .filter(|n| selected.contains(text(&n["id"])))
            .map(alignment::Rect::visual),
    );
    Ok(json!({"edges":edges,"handles":handles,"bounds":bounds}))
}

// Keep the inspector tied to the board primitives, including left-hand
// accents in plugins and saved snapshots when the plugin is unavailable.
fn strip_preview(args: &V) -> Result<V> {
    let mut node = args[0].clone();
    if args[2].is_object() {
        node["params"] = args[2].clone();
        if g::refresh(&mut node, &args[1]).is_err() {
            return Ok(V::Null);
        }
    }
    let params = &node["params"];
    let count = num(&params["count"]) as usize;
    let normal = count.saturating_sub(num(&params["highlight"]) as usize);
    let parts = g::node_parts(&node)?;
    let colors: Vec<_> = array(&parts)
        .iter()
        .filter(|p| p["kind"] == "rect")
        .take(count)
        .map(|p| paint(&p["fill"]))
        .collect();
    Ok(json!({"node":node,"normal":normal,"colors":colors}))
}

pub(super) fn invoke(tag: &str, args: &V) -> Result<V> {
    match tag {
        "labels" => {
            LABELS.set(Labels::from_ui(&args[0]));
            Ok(V::Null)
        }
        "strip" => strip_preview(args),
        "selection" => selection(args),
        "draw" => draw_layer(
            &args[0],
            &args[1],
            num(&args[2]),
            args[3] == true,
            &args[4],
            args[5] == true,
        ),
        "candidate" => candidate(&args[0]),
        "compare" => compare::compare(args),
        "thumb" => thumb(&args[0]),
        "vertices" => vertices::overlay(&args[0], &args[1], num(&args[2])),
        "sketch" => {
            let f = &args[1];
            let mut n = g::make_node(
                &args[0],
                &json!([f["x"], f["y"]]),
                &V::Null,
                "preview",
                "board",
            )?;
            n["frameMm"] = json!({"x":f["x"],"y":f["y"],"w":f["w"],"h":f["h"]});
            let mut out = String::from(r#"<g id="sketch-ghost" aria-hidden="true">"#);
            primitives(&mut out, &g::node_parts(&n)?);
            out.push_str("</g>");
            Ok(out.into())
        }
        "primitive" => {
            let mut out = String::new();
            primitive(&mut out, &args[0], None);
            Ok(out.into())
        }
        _ => Err(invalid("绘图操作无效")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board() -> V {
        json!({
            "boards":[{"widthMm":100,"heightMm":60}],
            "nodes":[
                {"id":"left","name":"A & B","type":"core.block","frameMm":{"x":5,"y":9,"w":20,"h":12},"params":{"title":"图 <1>"}},
                {"id":"right","name":"B","type":"core.shape","frameMm":{"x":70,"y":9,"w":15,"h":12},"params":{"shape":"rect"},"locks":{"position":true}}
            ],
            "edges":[{"id":"link","from":["left","out"],"to":["right","in"],"points":[[50,18]]}],
            "order":["left","right"]
        })
    }

    #[test]
    fn inspector_tracks_strip_preview_without_invalidating_committed_params() {
        let node = json!({"type":"core.strip","frameMm":{"x":1,"y":2,"w":30,"h":4},
            "overrides":{"accent":"#112233"},"params":{"count":25,"highlight":12}});
        let tmp = invoke("strip", &json!([node,null,{"count":3,"highlight":1}])).unwrap();
        assert_eq!(tmp["normal"], 2);
        assert_eq!(tmp["colors"], json!([g::PALE, g::PALE, "#112233"]));
        assert!(
            invoke("strip", &json!([node,null,{"count":3,"highlight":4}]))
                .unwrap()
                .is_null()
        );
        assert_eq!(invoke("strip", &json!([node])).unwrap()["normal"], 13);
    }

    #[test]
    fn real_geometry_and_selection_markup_are_separate() {
        let doc = board();
        let output = invoke(
            "draw",
            &json!([doc, ["left", "right", "link"], 4, false, null]),
        )
        .unwrap();
        let markup = text(&output["markup"]);
        assert_eq!(markup.matches("data-resize=").count(), 4);
        assert_eq!(markup.matches("class=\"knob\"").count(), 3);
        assert!(markup.contains(r#"data-id="link" data-point="0""#));
        assert!(markup.contains(r#"class="edge" data-id="link""#));
        assert!(markup.contains(r#"aria-label="A &amp; B""#));
        assert!(markup.contains(r#"data-id="right" class="locked""#));
        assert!(markup.contains(r#"data-resize="00" style="cursor:nwse-resize" x="3.45" y="7.45""#));
        assert_eq!(num(&output["bounds"]["w"]), 80.);
        let preview = candidate(&doc).unwrap();
        assert!(text(&preview).contains(r#"viewBox="0 0 100 60""#));
        assert!(text(&preview).contains("图 &lt;1&gt;"));
        assert!(!text(&preview).contains("data-"));
    }

    #[test]
    fn compare_views_share_a_crop_and_keep_markup_inert() {
        let before = board();
        let mut after = before.clone();
        after["nodes"][0]["frameMm"]["x"] = 10.into();
        let r = invoke(
            "compare",
            &json!([before,after,{"updated":["left"],"rerouted":["link"]}]),
        )
        .unwrap();
        assert_eq!(r["full"], "0 0 100 60");
        for side in ["left", "right"] {
            let s = text(&r[side]);
            assert!(s.contains("class=\"updated\"") && s.contains("class=\"rerouted\""));
            assert!(!s.contains("data-id="));
            assert!(s.contains("图 &lt;1&gt;"));
        }
        assert_ne!(r["left"], r["right"]);
    }

    #[test]
    fn ui_labels_are_escaped_and_do_not_change_shapes() {
        let labels =
            json!([{"edge":"Connector", "connect":"Ready <test>", "mismatch":"Wrong direction"}]);
        invoke("labels", &labels).unwrap();
        let output = invoke("draw", &json!([board(), [], 2, true, null])).unwrap();
        invoke("labels", &json!([])).unwrap();
        let markup = text(&output["markup"]);
        assert!(markup.contains(r#"aria-label="Connector""#));
        assert!(markup.contains("Ready &lt;test&gt;"));
        assert!(markup.contains("Wrong direction"));
        assert!(markup.contains("图 &lt;1&gt;"));
    }

    #[test]
    fn connecting_ports_shows_only_eligible_targets() {
        let output = invoke(
            "draw",
            &json!([board(), ["left"], 2, true, ["left", "out"]]),
        )
        .unwrap();
        let markup = text(&output["markup"]);
        assert!(!markup.contains("data-resize"));
        assert_eq!(markup.matches("data-port=").count(), 4);
        assert_eq!(markup.matches(r#"data-ok="true""#).count(), 1);
        assert!(markup.contains(r#"data-port="in" data-id="right" data-ok="true" cx="70" cy="15""#));
    }

    #[test]
    fn no_raw_svg_or_external_paint_interpolation() {
        let hostile = r#"<image href="https://invalid.test/"/>"#;
        let p = json!({"kind":"text","text":hostile,"fill":"url(https://invalid.test/)","x":hostile,"anchor":hostile});
        let out = invoke("primitive", &json!([p])).unwrap();
        assert!(text(&out).contains("&lt;image href=&quot;"));
        assert!(!text(&out).contains("url("));
        assert!(!text(&out).contains("<image"));
        let c = json!({"type":"test.pack@1.0.0/symbol","sizeMm":[20,40],"definition":{"parts":[{"kind":"path","d":hostile}]}});
        let out = thumb(&c).unwrap();
        assert!(text(&out).starts_with(r#"<svg viewBox="-4 -2 28 44">"#));
        assert!(!text(&out).contains("<image"));
    }
}

//! Native builds own the compressed vectors. The WebAssembly canvas has a
//! compact catalog and retains paths only for the board and active previews.
use super::*;
use std::{collections::HashMap, fmt::Write, sync::OnceLock};

struct Drawing {
    width: f64,
    height: f64,
    icon: bool,
    parts: Vec<V>,
    primary: String,
}

struct Row {
    raw: &'static [u8],
    diagram: bool,
    // Most entries only ever supply a thumbnail. Allocate the descriptor
    // and the parsed drawing separately on the first use on a board.
    item: OnceLock<Box<V>>,
    #[cfg(not(target_arch = "wasm32"))]
    drawing: OnceLock<Box<Drawing>>,
}

fn standard_ports() -> &'static V {
    static PORTS: OnceLock<V> = OnceLock::new();
    PORTS.get_or_init(|| {
        json!([
            {"id":"in","direction":"in","at":[0,0.5]},
            {"id":"out","direction":"out","at":[1,0.5]},
            {"id":"top","direction":"both","at":[0.5,0]},
            {"id":"bottom","direction":"both","at":[0.5,1]}
        ])
    })
}

impl Row {
    fn parse(&self) -> V {
        #[cfg(not(target_arch = "wasm32"))]
        let bytes = inflate(self.raw);
        #[cfg(target_arch = "wasm32")]
        let bytes = self.raw;
        serde_json::from_slice(bytes.as_ref()).expect("invalid bundled stencil")
    }

    fn descriptor(&self) -> V {
        let row = self.parse();
        let ty = format!("core.lib-{}", text(&row[0]));
        let tags: Vec<_> = text(&row[4]).split_whitespace().collect();
        // The shared source can spell integer dimensions as 24.0. Preserve
        // JSON.stringify's integer representation without rounding fractions.
        let size = [5, 6].map(|i: usize| number(real(&row[i])));
        json!({
            "type":ty,"label":row[1],"group":row[2],"source":row[3],"tags":tags,
            "kind":"component","sizeMm":size,
            "defaults":{"title":""},"ports":standard_ports()
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn load_artwork(&self) -> Drawing {
        self.decode(self.parse()).expect("invalid bundled vector")
    }

    fn decode(&self, mut row: V) -> Result<Drawing> {
        ensure(
            row.as_array().is_some_and(|v| v.len() >= 10)
                && real(&row[7]) > 0.
                && real(&row[8]) > 0.,
            "组件路径无效",
        )?;
        let mut primary = text(&row[10]).to_owned();
        let parts = match row[9].take() {
            V::String(raw) => {
                let mut parts: Vec<V> =
                    serde_json::from_str(&raw).map_err(|_| invalid("组件路径格式错误"))?;
                contrast(&mut parts, &mut primary);
                parts
            }
            V::Array(parts) => parts,
            _ => return Err(invalid("组件数据格式错误")),
        };
        let icon = self.diagram
            || matches!(text(&row[2]), "计算机与网络" | "科研" | "数学" | "图表")
            || matches!(text(&row[3]), "UML" | "线形箭头");
        Ok(Drawing {
            width: real(&row[7]),
            height: real(&row[8]),
            icon,
            primary,
            parts,
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn inflate(raw: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let mut bytes = Vec::with_capacity(raw.len());
    flate2::read::ZlibDecoder::new(raw)
        .read_to_end(&mut bytes)
        .expect("invalid built-in stencil payload");
    bytes
}

// Only trusted, compile-time resources use this format. Installed plugins
// continue through the normal archive and document validation paths.
#[cfg(not(target_arch = "wasm32"))]
fn visit_rows(mut visit: impl FnMut(&'static str, &'static [u8], bool)) {
    let common = include_bytes!(concat!(env!("OUT_DIR"), "/common.pack"));
    let diagram = include_bytes!(concat!(env!("OUT_DIR"), "/diagram.pack"));
    for (mut data, is_diagram) in [(common.as_slice(), false), (diagram.as_slice(), true)] {
        while !data.is_empty() {
            let end = data
                .iter()
                .position(|b| *b == 0)
                .expect("missing stencil id");
            let slug = std::str::from_utf8(&data[..end]).expect("invalid stencil id");
            let (size, payload) = data[end + 1..].split_at(4);
            let len = u32::from_le_bytes(size.try_into().unwrap()) as usize;
            let (raw, rest) = payload.split_at(len);
            visit(slug, raw, is_diagram);
            data = rest;
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn visit_rows(mut visit: impl FnMut(&'static str, &'static [u8], bool)) {
    // Keep uncompressed bytes only if a search, a full category or
    // a document using an actual library component needs them.
    fn catalog(data: &[u8]) -> String {
        use std::io::Read;
        let (length, packed) = data.split_at(4);
        let length = u32::from_le_bytes(length.try_into().unwrap()) as usize;
        let mut bytes = Vec::with_capacity(length + 1);
        flate2::read::ZlibDecoder::new(packed)
            .read_to_end(&mut bytes)
            .expect("invalid metadata");
        assert_eq!(bytes.len(), length);
        String::from_utf8(bytes).expect("invalid metadata text")
    }
    static COMMON: OnceLock<String> = OnceLock::new();
    static DIAGRAM: OnceLock<String> = OnceLock::new();
    let common =
        COMMON.get_or_init(|| catalog(include_bytes!(concat!(env!("OUT_DIR"), "/common.pack"))));
    let stencils =
        DIAGRAM.get_or_init(|| catalog(include_bytes!(concat!(env!("OUT_DIR"), "/diagram.pack"))));
    for (source, diagram) in [(common, false), (stencils, true)] {
        for line in source.lines().map(str::trim) {
            if matches!(line, "[" | "]" | "") {
                continue;
            }
            let raw = line.trim_end_matches(',');
            let slug = raw.split('"').nth(1).expect("missing bundled stencil id");
            visit(slug, raw.as_bytes(), diagram);
        }
    }
}

struct Library {
    index: HashMap<&'static str, usize>,
    rows: Vec<Row>,
    all: OnceLock<Vec<V>>,
}
fn library() -> &'static Library {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let mut index = HashMap::new();
        let mut rows = Vec::new();
        visit_rows(|slug, raw, diagram| {
            assert!(
                index.insert(slug, rows.len()).is_none(),
                "duplicate stencil"
            );
            rows.push(Row {
                raw,
                diagram,
                item: OnceLock::new(),
                #[cfg(not(target_arch = "wasm32"))]
                drawing: OnceLock::new(),
            });
        });
        Library {
            index,
            rows,
            all: OnceLock::new(),
        }
    })
}
fn index(ty: &str) -> Option<usize> {
    let slug = ty.strip_prefix("core.lib-")?;
    library().index.get(slug).copied()
}
pub fn items() -> &'static [V] {
    let lib = library();
    lib.all
        .get_or_init(|| lib.rows.iter().map(Row::descriptor).collect())
}
pub fn page(offset: usize, limit: usize) -> Vec<V> {
    let lib = library();
    let offset = offset.min(lib.rows.len());
    let end = offset.saturating_add(limit).min(lib.rows.len());
    if let Some(all) = lib.all.get() {
        return all[offset..end].to_vec();
    }
    lib.rows[offset..end].iter().map(Row::descriptor).collect()
}
pub fn get(ty: &str) -> Option<&'static V> {
    if ty == "core.photo" {
        static PHOTO: OnceLock<V> = OnceLock::new();
        return Some(PHOTO.get_or_init(||json!({
            "type":"core.photo","kind":"component","label":"实验照片","tags":["显微图","照片","photo"],
            "sizeMm":[120,80],"defaults":{"scale":null,"inset":null,"marks":[],"tone":"light"}
        })));
    }
    if ty == "core.chart" {
        static CHART: OnceLock<V> = OnceLock::new();
        return Some(CHART.get_or_init(||json!({
            "type":"core.chart","kind":"component","label":"数据图表","tags":["数据","表格","chart"],
            "sizeMm":[148,88],"defaults":{"kind":"line","data":[["X","Y"],["0","1"],["1","2"]],"header":true,
            "x":0,"series":[1],"title":"","xLabel":"","yLabel":"","palette":"ocean","legend":true,"markers":true,"values":true}
        })));
    }
    if ty == "core.vector" {
        static PATH: OnceLock<V> = OnceLock::new();
        return Some(PATH.get_or_init(|| json!({
            "type":"core.vector","kind":"component","label":"矢量路径","tags":["导入","SVG"],
            "sizeMm":[20,10],"defaults":{"d":"M 0 0 L 20 0 L 20 10 L 0 10 Z","w":20,"h":10,"sw":0.32,"stroke":true,"fill":true}
        })));
    }
    let i = index(ty)?;
    let lib = library();
    if let Some(all) = lib.all.get() {
        return all.get(i);
    }
    let row = &lib.rows[i];
    Some(row.item.get_or_init(|| Box::new(row.descriptor())))
}
// Fetch narrow rows in bounded batches. The browser needs no ports or
// defaults for catalog search, nor path strings for off-screen artwork.
pub fn labels(offset: usize) -> V {
    library()
        .rows
        .iter()
        .skip(offset)
        .take(256)
        .map(|row| {
            let mut value = row.parse();
            if let Some(fields) = value.as_array_mut() {
                fields.truncate(7);
            }
            value
        })
        .collect()
}

// Consecutive runs preserve the original category, source and result order.
// The overview needs only a few hundred runs rather than every label and tag.
#[cfg(target_arch = "wasm32")]
pub fn groups() -> V {
    serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/runs.json"))).unwrap()
}

#[cfg(target_arch = "wasm32")]
pub fn cards(indices: &V) -> Result<V> {
    static OVERVIEW: OnceLock<HashMap<usize, [String; 2]>> = OnceLock::new();
    let cards = OVERVIEW.get_or_init(|| {
        serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/cards.json"))).unwrap()
    });
    array(indices)
        .iter()
        .map(|id| {
            let index = id
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or_else(|| invalid("未知组件索引"))?;
            if let Some([slug, label]) = cards.get(&index) {
                return Ok(json!({"type":format!("core.lib-{slug}"),"label":label}));
            }
            let mut data = library()
                .rows
                .get(index)
                .ok_or_else(|| invalid("未知组件索引"))?
                .parse();
            Ok(json!({"type":format!("core.lib-{}",text(&data[0])), "label":data[1].take()}))
        })
        .collect()
}

// Only the common pack has translated shape names. Its order is the prefix
// of the static index, so the editor never copies vendor descriptors to search.
#[cfg(target_arch = "wasm32")]
pub fn common_labels() -> V {
    library()
        .rows
        .iter()
        .take_while(|row| !row.diagram)
        .map(|row| row.parse()[1].take())
        .collect()
}

#[cfg(target_arch = "wasm32")]
pub fn ranks(tokens: &V) -> V {
    // The bundled corpus is already NFKC (checked against every source row).
    // User input and dynamic plugins are normalized by the WebView.
    fn fold(input: &str) -> String {
        let mut s = input.to_lowercase();
        s.retain(|ch| !ch.is_whitespace() && !matches!(ch, '_' | '.' | '-' | '/'));
        s
    }
    // Reuse the label prefix of the search string, storing just its byte end.
    // Never build the index unless the user actually searches.
    static SEARCH: OnceLock<Vec<(String, usize)>> = OnceLock::new();
    let search = SEARCH.get_or_init(|| {
        library()
            .rows
            .iter()
            .map(|row| {
                let data = row.parse();
                let mut words = fold(text(&data[1]));
                let end = words.len();
                words.push_str("corelib");
                for i in [0, 3, 2, 4] {
                    words.push_str(&fold(text(&data[i])));
                }
                (words, end)
            })
            .collect()
    });
    let tokens: Vec<_> = array(tokens).iter().map(text).collect();
    let phrase = tokens.concat();
    search
        .iter()
        .map(|(words, end)| {
            let label = &words[..*end];
            V::from(if !tokens.iter().all(|t| words.contains(t)) {
                3
            } else if label == phrase {
                0
            } else if label.starts_with(&phrase) {
                1
            } else {
                2
            })
        })
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn stencil_source(ty: &str) -> Option<String> {
    String::from_utf8(inflate(library().rows[index(ty)?].raw)).ok()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn thumbnail(ty: &str) -> Result<String> {
    let i = index(ty).ok_or_else(|| invalid("未找到图形"))?;
    let row = &library().rows[i];
    // A quick scroll through every category must not pin every drawing.
    if let Some(draw) = row.drawing.get() {
        Ok(thumbnail_markup(draw, true))
    } else {
        Ok(thumbnail_markup(&row.load_artwork(), true))
    }
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static ACTIVE: std::cell::RefCell<HashMap<usize, std::rc::Rc<Drawing>>> = std::cell::RefCell::new(HashMap::new());
}

// The native host generates deltas from its own built-in library. Never
// accept geometry from the opened document as a substitute for a stencil.
#[cfg(target_arch = "wasm32")]
pub fn sync(delta: &V) -> Result<V> {
    let mut additions = Vec::new();
    for entry in array(&delta["add"]) {
        let data: V = serde_json::from_str(text(entry)).map_err(|_| invalid("组件数据无效"))?;
        let i = *library()
            .index
            .get(text(&data[0]))
            .ok_or_else(|| invalid("未知图形"))?;
        let row = &library().rows[i];
        ensure(
            array(&data).get(..7) == Some(array(&row.parse())),
            "图形索引不匹配",
        )?;
        additions.push((i, std::rc::Rc::new(row.decode(data)?)));
    }
    Ok(ACTIVE.with_borrow_mut(|active| {
        if delta["reset"] == true {
            active.clear();
        }
        for ty in array(&delta["drop"]) {
            if let Some(i) = index(text(ty)) {
                active.remove(&i);
            }
        }
        active.extend(additions);
        V::from(active.len())
    }))
}

#[cfg(target_arch = "wasm32")]
fn artwork(ty: &str) -> Result<std::rc::Rc<Drawing>> {
    let i = index(ty).ok_or_else(|| invalid("图形或标签无效"))?;
    ACTIVE
        .with_borrow(|active| active.get(&i).cloned())
        .ok_or_else(|| invalid("画板图形未载入"))
}

#[cfg(not(target_arch = "wasm32"))]
fn artwork(ty: &str) -> Result<&'static Drawing> {
    let i = index(ty).ok_or_else(|| invalid("图形或标签无效"))?;
    let row = &library().rows[i];
    Ok(row.drawing.get_or_init(|| Box::new(row.load_artwork())))
}
fn contrast(parts: &mut [V], primary: &mut String) {
    let mut colors = HashMap::new();
    let mut dark = 255u8;
    for p in parts.iter() {
        for channel in [&p[1], &p[2]] {
            if channel == "none" {
                continue;
            }
            if !color(channel) {
                return;
            }
            let key = text(channel);
            let rgb = [1, 3, 5].map(|i| u8::from_str_radix(&key[i..i + 2], 16).unwrap());
            dark = dark.min(*rgb.iter().min().unwrap());
            if dark < 180 {
                return;
            }
            colors.insert(key.to_owned(), rgb);
        }
    }
    if dark == 255 {
        return;
    }
    let adjust = |s: &str| {
        colors.get(s).map(|rgb| {
            let [r, g, b] =
                rgb.map(|c| nearest(255. - (255 - c) as f64 * 116. / (255 - dark) as f64) as u8);
            format!("#{r:02x}{g:02x}{b:02x}")
        })
    };
    for p in parts {
        for i in [1, 2] {
            if let Some(replacement) = adjust(text(&p[i])) {
                p[i] = replacement.into()
            }
        }
    }
    if let Some(replacement) = adjust(primary) {
        *primary = replacement;
    }
}

fn paint<'a>(token: &'a str, style: &'a V) -> &'a str {
    match token {
        "accent" => style["accent"].as_str().unwrap_or(BLUE),
        "fill" => style["fill"].as_str().unwrap_or("#EDF3FA"),
        "ink" => style["ink"].as_str().unwrap_or(INK),
        _ => token,
    }
}

/// Discover the editable roles in a stencil without materializing its SVG
/// paths. Multi-colour icons expose their primary paint, not arbitrary fills.
#[cfg(not(target_arch = "wasm32"))]
pub fn brush_defaults(n: &V) -> Result<V> {
    let drawing = artwork(text(&n["type"]))?;
    let mut fields = json!({"ink":INK,"weight":500,"size":8});
    for part in &drawing.parts {
        for channel in [&part[1], &part[2]] {
            let value = text(channel);
            match value {
                "none" => (),
                "fill" => fields["fill"] = paint(value, &V::Null).into(),
                "accent" => fields["accent"] = BLUE.into(),
                _ if value == drawing.primary => fields["accent"] = paint(value, &V::Null).into(),
                _ => (),
            }
        }
        if part[2] != "none" {
            fields["strokePt"] = V::Null;
        }
    }
    Ok(fields)
}
pub fn thumb(ty: &str) -> Result<String> {
    let draw = artwork(ty)?;
    #[cfg(target_arch = "wasm32")]
    let draw = draw.as_ref();
    Ok(thumbnail_markup(draw, false))
}
fn thumbnail_markup(draw: &Drawing, interactive: bool) -> String {
    let pad = draw.width.max(draw.height) * 0.04;
    // The tile needs a margin. A live drag uses the original coordinate
    // system so the preview and inserted path occupy the same frame.
    let frame = if interactive {
        format!(r#" data-frame="0 0 {} {}""#, draw.width, draw.height)
    } else {
        String::new()
    };
    let mut html = format!(
        r#"<svg aria-hidden="true" viewBox="{} {} {} {}" stroke-linejoin="round"{frame}>"#,
        -pad,
        -pad,
        draw.width + 2. * pad,
        draw.height + 2. * pad
    );
    for p in &draw.parts {
        write!(
            html,
            r#"<path d="{}" fill="{}" stroke="{}" stroke-width="{}"/>"#,
            text(&p[0]),
            paint(text(&p[1]), &V::Null),
            paint(text(&p[2]), &V::Null),
            real(&p[3])
        )
        .unwrap();
    }
    html.push_str("</svg>");
    html
}
pub fn parts(n: &V) -> Result<V> {
    let draw = artwork(text(&n["type"]))?;
    let [x, y, w, h] = frame(n);
    let style = &n["overrides"];
    let title = text(&n["params"]["title"]);
    let size = style["size"].as_f64().unwrap_or(8.) * 25.4 / 72.;
    let scale = style["printScale"].as_f64().unwrap_or(1.);
    let bottom = if draw.icon && !title.is_empty() {
        (h * 0.4).min(size * 1.6)
    } else {
        0.
    };
    let sx = w / draw.width;
    let sy = (h - bottom) / draw.height;
    let resolve = |v: &V| {
        if v == draw.primary.as_str() && style["accent"].is_string() {
            style["accent"].clone()
        } else {
            V::from(paint(text(v), style))
        }
    };
    let mut out = Vec::with_capacity(draw.parts.len() + 1);
    for p in &draw.parts {
        let d = paths::transform(text(&p[0]), x, y, sx, sy)?;
        let sw = if p[2] == "none" {
            0.
        } else {
            // Frame dimensions already include printScale. Only the minimum
            // and maximum pen widths need to follow the publication scale.
            round((real(&p[3]) * sx.min(sy) / scale).clamp(0.09, 2.)) * scale
        };
        out.push(json!({"kind":"path","d":d,"fill":resolve(&p[1]),"stroke":resolve(&p[2]),"sw":number(sw),"id":n["id"]}));
    }
    if !title.is_empty() {
        let baseline = y + if draw.icon { h - bottom / 2. } else { h / 2. } + size * 0.33;
        out.push(
            json!({"kind":"text","text":title,"x":number(round(x+w/2.)),"y":number(round(baseline)),
            "size":size,"weight":number(style["weight"].as_f64().unwrap_or(500.)),"anchor":"middle",
            "fill":style["ink"].as_str().unwrap_or(INK),"id":n["id"]}),
        );
    }
    drawing::pen(&mut out, style)?;
    Ok(V::Array(out))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn packed_rows_preserve_all_original_bytes_and_order() {
    let mut original = [
        (include_str!("../../../packages/shapes/common.json"), false),
        (include_str!("../../../packages/shapes/diagram.json"), true),
    ]
    .into_iter()
    .flat_map(|(source, diagram)| {
        source
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("[\""))
            .map(move |line| (line.trim_end_matches(','), diagram))
    });
    visit_rows(|slug, packed, diagram| {
        let (line, expected_kind) = original.next().expect("extra stencil");
        assert_eq!(diagram, expected_kind);
        assert_eq!(line.split('"').nth(1), Some(slug));
        assert_eq!(inflate(packed), line.as_bytes(), "{slug}");
    });
    assert!(original.next().is_none(), "missing stencils");
}

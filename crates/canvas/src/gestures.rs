//! Derive disposable previews and the operation list that will be validated by
//! the native document engine. The incremental preview keeps a disposable
//! board for one gesture and always computes deltas from its starting state.
use super::*;
use alignment::{bounds, Rect};

fn position(doc: &V, shape: Rect) -> [f64; 2] {
    let page = &doc["boards"][0];
    let (width, height) = (num(&page["widthMm"]), num(&page["heightMm"]));
    let (w, h) = (shape.w, shape.h);
    let mut x = (width - w) / 2.;
    let mut y = (height - h) / 2.;
    let overlaps = |x: f64, y: f64| {
        array(&doc["nodes"]).iter().any(|n| {
            let f = Rect::from(&n["frameMm"]);
            x < f.x + f.w + 2. && x + w + 2. > f.x && y < f.y + f.h + 2. && y + h + 2. > f.y
        })
    };
    if overlaps(x, y) {
        let mut j = 5.;
        'rows: while j + h < height.min(5000.) - 2. {
            let mut i = 5.;
            while i + w < width.min(5000.) - 2. {
                if !overlaps(i, j) {
                    x = i;
                    y = j;
                    break 'rows;
                }
                i += 4.;
            }
            j += 4.;
        }
    }
    [
        round(x.min(width - w).max(0.)),
        round(y.min(height - h).max(0.)),
    ]
}

fn tile(c: &V, catalog: &V) -> Result<Rect> {
    if c["kind"] != "template" || c["definition"]["format"] == "scidraw.fragment" {
        return Ok(Rect {
            x: 0.,
            y: 0.,
            w: num(&c["sizeMm"][0]),
            h: num(&c["sizeMm"][1]),
        });
    }
    let prefix = text(&c["type"]).split('/').next().unwrap_or("");
    let mut frames = vec![];
    for n in array(&c["definition"]["nodes"]) {
        let name = text(&n["type"]).replacen("self:", &format!("{prefix}/"), 1);
        let item = array(catalog)
            .iter()
            .find(|v| v["type"] == name)
            .ok_or_else(|| invalid("模板缺少组件"))?;
        frames.push(Rect {
            x: num(&n["atMm"][0]),
            y: num(&n["atMm"][1]),
            w: num(&item["sizeMm"][0]),
            h: num(&item["sizeMm"][1]),
        });
    }
    bounds(frames).ok_or_else(|| invalid("模板没有图元"))
}
fn placement(args: &V) -> Result<V> {
    let (doc, c, catalog, at) = (&args[0], &args[1], &args[2], &args[3]);
    let page = &doc["boards"][0];
    let shape = tile(c, catalog)?;
    let (w, h) = (shape.w, shape.h);
    let x = (num(&at[0]) - w / 2.)
        .min(num(&page["widthMm"]) - w)
        .max(0.);
    let y = (num(&at[1]) - h / 2.)
        .min(num(&page["heightMm"]) - h)
        .max(0.);
    let mut feedback = alignment::insert(
        doc,
        Rect { x, y, w, h },
        num(&args[4]),
        args[5] == true,
        num(&args[6]),
    );
    feedback["atMm"] = json!([
        round(num(&feedback["x"]) - shape.x),
        round(num(&feedback["y"]) - shape.y)
    ]);
    feedback["w"] = w.into();
    feedback["h"] = h.into();
    Ok(feedback)
}

// A group.move commit also translates manual bends when both ends of
// the connector share the translation. Plain multiselect keeps v0.4 behavior.
pub(super) fn moving_links(doc: &V, ids: &V) -> Vec<usize> {
    if array(&doc["groups"]).is_empty() || array(&doc["edges"]).is_empty() {
        return vec![];
    }
    let selected: std::collections::HashSet<_> = array(ids).iter().map(text).collect();
    if !array(&doc["groups"]).iter().any(|g| {
        array(&g["members"])
            .iter()
            .any(|id| selected.contains(text(id)))
    }) {
        return vec![];
    }
    let moved: std::collections::HashSet<_> = array(&doc["nodes"])
        .iter()
        .filter(|n| alignment::movable(n, ids))
        .map(|n| text(&n["id"]))
        .collect();
    array(&doc["edges"])
        .iter()
        .enumerate()
        .filter_map(|(i, edge)| {
            (!array(&edge["points"]).is_empty()
                && ["from", "to"]
                    .iter()
                    .all(|&k| moved.contains(text(&edge[k][0]))))
            .then_some(i)
        })
        .collect()
}
fn movement(doc: &mut V, ids: &V, dx: f64, dy: f64) -> V {
    for i in moving_links(doc, ids) {
        if let Some(points) = doc["edges"][i]["points"].as_array_mut() {
            for point in points {
                *point = json!([round(num(&point[0]) + dx), round(num(&point[1]) + dy)]);
            }
        }
    }
    let mut ops = vec![];
    if let Some(nodes) = doc["nodes"].as_array_mut() {
        for n in nodes.iter_mut().filter(|n| alignment::movable(n, ids)) {
            let f = Rect::from(&n["frameMm"]);
            let x = round(f.x + dx);
            let y = round(f.y + dy);
            n["frameMm"]["x"] = x.into();
            n["frameMm"]["y"] = y.into();
            ops.push(json!({"op":"node.move","id":n["id"],"atMm":[x,y]}));
        }
    }
    ops.into()
}
pub(super) fn drag(doc: &mut V, t: &V, unit: f64, smart: bool, step: f64) -> Result<V> {
    let id = &t["key"];
    let raw = &t["raw"];
    let (dx, dy) = (num(&raw["dx"]), num(&raw["dy"]));
    let page = &doc["boards"][0];
    let (xy, ops) = match text(&t["mode"]) {
        "move" => {
            let ids = &t["ids"];
            let feedback = alignment::movement(doc, ids, dx, dy, unit, smart, step);
            let (x, y) = (num(&feedback["dx"]), num(&feedback["dy"]));
            let ops = if x == 0. && y == 0. {
                json!([])
            } else {
                movement(doc, ids, x, y)
            };
            let at = alignment::selection(doc, ids, true).map(|f| [f.x, f.y]);
            return Ok(
                json!({"ops":ops,"point":at,"gridAxes":feedback["gridAxes"],"guides":feedback["guides"]}),
            );
        }
        "edge" => {
            let xy = alignment::point(num(&raw["end"][0]), num(&raw["end"][1]), step, page);
            let pts = doc["edges"]
                .as_array_mut()
                .and_then(|v| v.iter_mut().find(|e| e["id"] == *id))
                .and_then(|e| e["points"].as_array_mut())
                .ok_or_else(|| invalid("连线不存在"))?;
            if let Some(index) = text(&t["point"])
                .parse::<usize>()
                .ok()
                .or_else(|| t["point"].as_u64().map(|x| x as usize))
            {
                *pts.get_mut(index).ok_or_else(|| invalid("折点不存在"))? = json!(xy)
            } else {
                pts.push(json!(xy))
            }
            (xy, json!([{"op":"edge.setWaypoints","id":id,"points":pts}]))
        }
        "resize" => {
            let page = page.clone();
            let node = doc["nodes"]
                .as_array_mut()
                .and_then(|v| v.iter_mut().find(|n| n["id"] == *id))
                .ok_or_else(|| invalid("图元不存在"))?;
            let mut f = Rect::from(&node["frameMm"]);
            let corner = text(&t["corner"]);
            let (right, bottom) = (corner.starts_with('1'), corner.ends_with('1'));
            let x = f.x + if right { f.w } else { 0. };
            let y = f.y + if bottom { f.h } else { 0. };
            let xy = alignment::point(round(x + dx), round(y + dy), step, &page);
            if !right {
                f.x = xy[0]
            }
            if !bottom {
                f.y = xy[1]
            }
            f.w = round(f.w + if right { xy[0] - x } else { x - xy[0] });
            f.h = round(f.h + if bottom { xy[1] - y } else { y - xy[1] });
            if f.w <= 0. || f.h <= 0. {
                return Ok(V::Null);
            }
            node["frameMm"] = json!(f);
            (
                xy,
                json!([{"op":"node.move","id":id,"atMm":[f.x,f.y]},{"op":"node.resize","id":id,"patch":{"w":f.w,"h":f.h}}]),
            )
        }
        _ => return Err(invalid("未知拖动模式")),
    };
    Ok(
        json!({"ops":ops,"point":xy,"gridAxes":if step>0.{json!(["x","y"])}else{json!([])},"guides":[]}),
    )
}
fn marquee(args: &V) -> V {
    let (p, q) = (&args[1], &args[2]);
    let (a, b, c, d) = (num(&p[0]), num(&p[1]), num(&q[0]), num(&q[1]));
    let (x, y, x1, y1) = (a.min(c), b.min(d), a.max(c), b.max(d));
    let (dx, dy) = (num(&args[3]), num(&args[4]));
    let ids: Vec<_> = array(&args[0]["nodes"])
        .iter()
        .filter(|n| {
            let f = Rect::from(&n["frameMm"]);
            if dx >= 0. {
                f.x >= x && f.x + f.w <= x1 && f.y >= y && f.y + f.h <= y1
            } else {
                f.x < x1 && f.x + f.w > x && f.y < y1 && f.y + f.h > y
            }
        })
        .map(|n| &n["id"])
        .collect();
    json!({"ids":ids,"x":x,"y":y,"width":dx.abs(),"height":dy.abs()})
}
fn duplicate(ns: &V, edges: &V) -> V {
    let nodes: Vec<_> = array(ns).iter().filter(|n| n["from"].is_null()).collect();
    let mut names = std::collections::BTreeMap::new();
    let mut ops = vec![];
    for (i, n) in nodes.iter().enumerate() {
        let id = format!("$copy{i}");
        let f = Rect::from(&n["frameMm"]);
        ops.push(json!({"op":"node.create","type":n["type"],"atMm":[f.x+3.,f.y+3.],"params":n["params"],"bind":id}));
        names.insert(text(&n["id"]), id);
    }
    for n in &nodes {
        let id = &names[text(&n["id"])];
        let f = &n["frameMm"];
        if n["snapshot"].is_null() {
            ops.push(json!({"op":"node.resize","id":id,"patch":{"w":f["w"],"h":f["h"]}}))
        }
        if n["overrides"].as_object().is_some_and(|p| !p.is_empty()) {
            ops.push(json!({"op":"style.patch","id":id,"patch":n["overrides"]}))
        }
        ops.push(json!({"op":"node.rename","id":id,"name":n["name"]}));
        ops.push(json!({"op":"lock.patch","id":id,"patch":n["locks"]}));
    }
    for e in array(edges) {
        if let (Some(a), Some(b)) = (names.get(text(&e["from"][0])), names.get(text(&e["to"][0]))) {
            ops.push(json!({"op":"edge.connect","from":[a,e["from"][1]],"to":[b,e["to"][1]]}))
        }
    }
    ops.into()
}

pub(super) fn invoke(tag: &str, mut args: V) -> Result<V> {
    match tag {
        "patch" => return preview::update(args),
        "finish" => return Ok(preview::finish()),
        _ => {}
    }
    let mut doc = args[0].take();
    Ok(match tag {
        "tile" => {
            args[0] = doc;
            return placement(&args);
        }
        "insert" => json!(position(&doc, tile(&args[1], &args[2])?)),
        "marquee" => {
            args[0] = doc;
            marquee(&args)
        }
        "drag" | "preview" => {
            let unit = num(&args[2]);
            let mut result = drag(&mut doc, &args[1], unit, args[3] == true, num(&args[4]))?;
            if result.is_null() {
                return Ok(V::Null);
            }
            if tag == "drag" {
                result["doc"] = doc;
            } else {
                // Keep the disposable document inside WASM. A temporarily blocked
                // route still needs its drop operations validated by the host.
                result["artwork"] = artwork::draw(&doc, &args[5], unit, args[6] == true, &args[7])
                    .unwrap_or(V::Null);
            }
            result
        }
        "nudge" => {
            let step = if args[3] == true { 1. } else { 0.1 };
            let (dx, dy) = match text(&args[2]) {
                "ArrowLeft" => (-step, 0.),
                "ArrowRight" => (step, 0.),
                "ArrowDown" => (0., step),
                _ => (0., -step),
            };
            movement(&mut doc, &args[1], dx, dy)
        }
        "duplicate" => duplicate(&doc, &args[1]),
        "align" => {
            let mut ns = array(&doc).iter().filter(|n| n["from"].is_null());
            let Some(first) = ns.next() else {
                return Ok(json!([]));
            };
            let a = &first["frameMm"];
            ns.map(|n| {
                let f = &n["frameMm"];
                let at = if args[1] == "alignX" {
                    json!([a["x"], f["y"]])
                } else {
                    json!([f["x"], a["y"]])
                };
                json!({"op":"node.move","id":n["id"],"atMm":at})
            })
            .collect()
        }
        "bend" => {
            let edge = &args[1];
            let pts = scidraw_geometry::route(&doc, edge)?;
            let count = array(&pts).len();
            if count < 2 {
                return Err(invalid("连线路径过短"));
            }
            let (p, q) = (&pts[count - 2], &pts[count - 1]);
            let mut points = array(&edge["points"]).to_vec();
            points.push(json!([
                (num(&p[0]) + num(&q[0])) / 2.,
                (num(&p[1]) + num(&q[1])) / 2. + 4.
            ]));
            json!([{"op":"edge.setWaypoints","id":edge["id"],"points":points}])
        }
        _ => return Err(invalid("未知操作")),
    })
}

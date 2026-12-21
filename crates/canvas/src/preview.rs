//! A WebView owns a single synchronous WASM instance and a single pointer drag.
//! Keep only the active board until pointerup/cancel. Geometry is always relative
//! to the starting document. Only the last successfully painted links are cached.
use super::*;
use scidraw_geometry as g;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
};

thread_local! {
    static ACTIVE: RefCell<Option<Preview>> = const {RefCell::new(None)};
}

pub fn finish() -> V {
    ACTIVE.with_borrow_mut(|state| *state = None);
    V::Null
}

pub fn update(mut args: V) -> Result<V> {
    ACTIVE.with_borrow_mut(|state| {
        if !args[0].is_null() {
            *state = None;
            let doc = args[0].take();
            *state = Some(Preview::new(doc, &args)?);
        }
        state
            .as_mut()
            .ok_or_else(|| invalid("拖动预览已结束"))?
            .update(&args)
    })
}

struct Preview {
    doc: V,
    gesture: V,
    // Document indices in paint order and the original values a drag can modify.
    order: Vec<usize>,
    frames: Vec<(usize, V)>,
    waypoints: Vec<(usize, V)>,
    painted_resize: Option<[f64; 4]>,
    paths: Vec<g::EdgeRoute>,
    selected: V,
    zoom: f64,
}

impl Preview {
    fn new(doc: V, args: &V) -> Result<Self> {
        let t = &args[1];
        let nodes = array(&doc["nodes"]);
        let indices: HashMap<_, _> = nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (text(&n["id"]), i))
            .collect();
        let order = array(&doc["order"])
            .iter()
            .map(|id| {
                indices
                    .get(text(id))
                    .copied()
                    .ok_or_else(|| invalid("绘制顺序无效"))
            })
            .collect::<Result<Vec<_>>>()?;
        let mode = text(&t["mode"]);
        let frames = nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| match mode {
                "move" => alignment::movable(n, &t["ids"]),
                "resize" | "rotate" | "skew" | "vertex" => n["id"] == t["key"],
                _ => false,
            })
            .map(|(i, n)| {
                (
                    i,
                    if matches!(mode, "rotate" | "skew" | "vertex") {
                        n.clone()
                    } else {
                        n["frameMm"].clone()
                    },
                )
            })
            .collect();
        let affected = match mode {
            "edge" => array(&doc["edges"])
                .iter()
                .position(|e| e["id"] == t["key"])
                .into_iter()
                .collect(),
            "move" => gestures::moving_links(&doc, &t["ids"]),
            _ => vec![],
        };
        let waypoints = affected
            .into_iter()
            .map(|i| (i, doc["edges"][i]["points"].clone()))
            .collect();
        Ok(Self {
            paths: g::board_routes(&doc)?,
            doc,
            gesture: t.clone(),
            order,
            frames,
            waypoints,
            painted_resize: None,
            selected: args.get(8).unwrap_or(&args[5]).clone(),
            zoom: artwork::zoom(num(&args[2]))?,
        })
    }

    fn update(&mut self, args: &V) -> Result<V> {
        let t = &args[1];
        if ["mode", "key", "ids", "corner", "point"]
            .iter()
            .any(|&key| t[key] != self.gesture[key])
        {
            return Err(invalid("预览对象已改变，请重新拖动"));
        }
        // Restore just the modified fields, even after an invalid preview.
        for (i, frame) in &self.frames {
            if frame.get("frameMm").is_some() {
                self.doc["nodes"][*i] = frame.clone();
            } else {
                self.doc["nodes"][*i]["frameMm"] = frame.clone();
            }
        }
        for (i, points) in &self.waypoints {
            self.doc["edges"][*i]["points"] = points.clone();
        }
        let mut result = gestures::drag(
            &mut self.doc,
            t,
            num(&args[2]),
            args[3] == true,
            num(&args[4]),
        )?;
        if !result.is_null() {
            // As with gesture.preview, blocked routing still returns pending
            // operations for validation but never advances the visible frame.
            result["artwork"] = self.artwork(args).unwrap_or(V::Null);
        }
        Ok(result)
    }

    fn artwork(&mut self, args: &V) -> Result<V> {
        let sel = &args[5];
        let selected: HashSet<_> = array(sel).iter().map(text).collect();
        let zoom = artwork::zoom(num(&args[2]))?;
        let paths = g::board_routes(&self.doc)?;
        let mut handles = String::new();
        let mut edges = vec![];
        for (i, edge) in array(&self.doc["edges"]).iter().enumerate() {
            let chosen = selected.contains(text(&edge["id"]));
            if paths[i] != self.paths[i]
                || zoom != self.zoom
                || chosen != alignment::selected(edge, &self.selected)
            {
                let mut html = String::new();
                artwork::edge_svg(&mut html, edge, &paths[i], chosen, zoom);
                edges.push(json!([edge["id"], html]));
            }
            if chosen {
                artwork::edge_handles(&mut handles, edge, &paths[i], zoom);
            }
        }
        let mut moved = vec![];
        let mut resized = vec![];
        let mut painted_resize = self.painted_resize;
        for (i, initial) in &self.frames {
            let n = &self.doc["nodes"][*i];
            let frame = &n["frameMm"];
            if initial.get("frameMm").is_some() {
                let mut html = String::new();
                artwork::node_svg(&mut html, n)?;
                resized.push(json!([n["id"], html]));
            } else if self.gesture["mode"] == "resize" {
                // Several pointer events can snap to the same grid point.
                let coords = |f: &V| ["x", "y", "w", "h"].map(|key| num(&f[key]));
                let next = coords(frame);
                if next == self.painted_resize.unwrap_or_else(|| coords(initial)) {
                    continue;
                }
                let mut html = String::new();
                artwork::node_svg(&mut html, n)?;
                resized.push(json!([n["id"], html]));
                painted_resize = Some(next);
            } else {
                moved.push(json!([
                    n["id"],
                    num(&frame["x"]) - num(&initial["x"]),
                    num(&frame["y"]) - num(&initial["y"])
                ]));
            }
        }
        for &i in &self.order {
            let node = &self.doc["nodes"][i];
            let chosen = selected.contains(text(&node["id"]));
            artwork::node_handles(
                &mut handles,
                node,
                chosen,
                selected.len() == 1,
                zoom,
                args[6] == true,
                &args[7],
            )?;
        }
        self.painted_resize = painted_resize;
        self.paths = paths;
        self.selected = sel.clone();
        self.zoom = zoom;
        Ok(
            json!({"edges":edges, "moved":moved,"resized":resized,"handles":handles,
            "bounds":alignment::selection(&self.doc,sel,false)}),
        )
    }
}

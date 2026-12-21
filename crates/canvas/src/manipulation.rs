//! Pointer gestures use board coordinates and the original frame on every
//! move. No intermediate preview is ever folded into the next calculation.
use super::*;
use alignment::Rect;
use scidraw_geometry::transform::{apply, constrained, inverse, matrix, vector};

pub(super) fn dimension(n: &V, key: &str, value: f64) -> V {
    let f = Rect::from(&n["frameMm"]);
    let mut patch = json!({key:value});
    if constrained(n) && f.w > 0. && f.h > 0. {
        if key == "w" {
            patch["h"] = round(value * f.h / f.w).into();
        }
        if key == "h" {
            patch["w"] = round(value * f.w / f.h).into();
        }
    }
    patch
}

pub(super) fn sketch(doc: &V, args: &V) -> Result<V> {
    let c = &args[1];
    let unit = num(&args[4]);
    let step = num(&args[6]);
    let page = &doc["boards"][0];
    let (bw, bh) = (num(&page["widthMm"]), num(&page["heightMm"]));
    let (w0, h0) = (num(&c["sizeMm"][0]), num(&c["sizeMm"][1]));
    if w0 <= 0. || h0 <= 0. || bw <= 0. || bh <= 0. || !text(&c["type"]).starts_with("core.") {
        return Err(invalid("无法调整组件尺寸"));
    }
    let snap = |point: &V| {
        let x = num(&point[0]).clamp(0., bw);
        let y = num(&point[1]).clamp(0., bh);
        alignment::insert(
            doc,
            Rect { x, y, w: 0., h: 0. },
            unit,
            args[5] == true,
            step,
        )
    };
    let a = snap(&args[2]);
    let mut b = snap(&args[3]);
    let (u, v) = (num(&a["x"]), num(&a["y"]));
    let dx = num(&b["x"]) - u;
    let dy = num(&b["y"]) - v;
    let (mut w, mut h) = (round(dx.abs()), round(dy.abs()));
    let lock = constrained(c) ^ (args[7] == true);
    let (neg_x, neg_y) = (
        dx < 0. || dx == 0. && u >= bw,
        dy < 0. || dy == 0. && v >= bh,
    );
    if lock {
        // Shift gives a square or a circle with the plain rectangle / ellipse tools.
        let ratio = if matches!(text(&c["type"]), "core.shape" | "core.ellipse") {
            1.
        } else {
            w0 / h0
        };
        let max_w = if neg_x { u } else { bw - u };
        let max_h = if neg_y { v } else { bh - v };
        w = w.max(h * ratio).min(max_w).min(max_h * ratio);
        h = round(w / ratio);
        w = round(w);
    }
    if w < 0.05 || h < 0.05 {
        return Ok(V::Null);
    }
    let x = round(if neg_x { u - w } else { u });
    let y = round(if neg_y { v - h } else { v });
    let p = [
        round(if neg_x { x } else { x + w }),
        round(if neg_y { y } else { y + h }),
    ];
    let changed = [
        (p[0] - num(&b["x"])).abs() > 0.001,
        (p[1] - num(&b["y"])).abs() > 0.001,
    ];
    if let Some(guides) = b.get_mut("guides").and_then(V::as_array_mut) {
        guides.retain(|g| !changed[usize::from(g["axis"] == "y")]);
    }
    if let Some(axes) = b.get_mut("gridAxes").and_then(V::as_array_mut) {
        axes.retain(|a| !changed[usize::from(a == "y")]);
    }
    Ok(
        json!({"x":x,"y":y,"w":w,"h":h,"locked":lock,"guides":b["guides"],"gridAxes":b["gridAxes"],"point":p,
        "ops":[{"op":"node.create","type":c["type"],"atMm":[x,y],"bind":"$draw"},
               {"op":"node.resize","id":"$draw","patch":{"w":w,"h":h}}]}),
    )
}

pub(super) fn drag(doc: &mut V, t: &V, step: f64) -> Result<V> {
    let page = doc["boards"][0].clone();
    let id = &t["key"];
    let node = doc["nodes"]
        .as_array_mut()
        .and_then(|nodes| nodes.iter_mut().find(|n| n["id"] == *id))
        .ok_or_else(|| invalid("图元不存在"))?;
    if node["locks"]["position"] == true {
        return Ok(V::Null);
    }
    let f = Rect::from(&node["frameMm"]);
    let (cx, cy) = (f.x + f.w / 2., f.y + f.h / 2.);
    let raw = &t["raw"];
    let (dx, dy) = (num(&raw["dx"]), num(&raw["dy"]));
    let m = matrix(node);
    let shift = t["shift"] == true;
    if t["mode"] == "rotate" || t["mode"] == "skew" {
        let (key, mut angle) = if t["mode"] == "rotate" {
            let a = num(&t["start"][0]) - cx;
            let b = num(&t["start"][1]) - cy;
            if (b + dy).hypot(a + dx) < 0.001 {
                return Ok(V::Null);
            }
            let change = (b + dy).atan2(a + dx) - b.atan2(a);
            (
                "rotationDeg",
                num(&node["rotationDeg"]) + change.to_degrees(),
            )
        } else {
            let [vx, _] = vector(inverse(m), [dx, dy]);
            let sign = if (node["flipX"] == true) == (node["flipY"] == true) {
                1.
            } else {
                -1.
            };
            let tangent = num(&node["skewDeg"]).to_radians().tan() - sign * 2. * vx / f.h;
            ("skewDeg", tangent.atan().to_degrees())
        };
        if shift {
            angle = (angle / 15.).round() * 15.;
        }
        angle = round(if key == "rotationDeg" {
            (angle + 180.).rem_euclid(360.) - 180.
        } else {
            angle.clamp(-65., 65.)
        });
        node[key] = angle.into();
        return Ok(
            json!({"ops":[{"op":"node.transform","id":id,"patch":{key:angle}}],"angle":angle,"gridAxes":[],"guides":[]}),
        );
    }
    if node.get("snapshot").is_some() {
        return Ok(V::Null);
    }
    let factor = |ch: u8| match ch {
        b'0' => -1.,
        b'1' => 1.,
        _ => 0.,
    };
    let [i, j] = text(&t["corner"]).as_bytes() else {
        return Ok(V::Null);
    };
    let (sx, sy) = (factor(*i), factor(*j));
    let handle = apply(m, [cx + sx * f.w / 2., cy + sy * f.h / 2.]);
    let target = alignment::point(round(handle[0] + dx), round(handle[1] + dy), step, &page);
    let [qx, qy] = vector(inverse(m), [target[0] - handle[0], target[1] - handle[1]]);
    let (mut dw, mut dh) = (sx * qx, sy * qy);
    let locked = constrained(node) ^ shift;
    if locked {
        let k = if sy == 0. || sx != 0. && (dw / f.w).abs() >= (dh / f.h).abs() {
            dw / f.w
        } else {
            dh / f.h
        };
        dw = f.w * k;
        dh = f.h * k;
    }
    let (w, h) = (round(f.w + dw), round(f.h + dh));
    if w < 0.05 || h < 0.05 {
        return Ok(V::Null);
    }
    let offset = vector(m, [sx * (w - f.w) / 2., sy * (h - f.h) / 2.]);
    let x = round(cx + offset[0] - w / 2.);
    let y = round(cy + offset[1] - h / 2.);
    let point = [
        round(handle[0] + offset[0] * 2.),
        round(handle[1] + offset[1] * 2.),
    ];
    let mut axes = vec![];
    if step > 0. {
        if (point[0] - target[0]).abs() < 0.001 {
            axes.push("x");
        }
        if (point[1] - target[1]).abs() < 0.001 {
            axes.push("y");
        }
    }
    node["frameMm"] = json!({ "x":x,"y":y,"w":w,"h":h });
    Ok(
        json!({"ops":[{"op":"node.move","id":id,"atMm":[x,y]},{"op":"node.resize","id":id,"patch":{"w":w,"h":h}}],
        "point":point,"gridAxes":axes,"guides":[], "size":[w,h], "locked":locked}),
    )
}

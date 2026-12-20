//! The WebView receives thumbnails for the visible tiles and source drawings
//! only for the active board and agent proposal previews.
use crate::Res;
use serde_json::{json, Value};
use std::{collections::BTreeSet, iter};

pub(super) fn thumbnails(keys: &[String]) -> Res<Vec<String>> {
    if keys.len() > 64 {
        return Err("每次最多请求 64 个缩略图。".into());
    }
    keys.iter()
        .map(|key| {
            scidraw_geometry::thumbnail(key).map_err(|err| {
                err["message"]
                    .as_str()
                    .unwrap_or("无法生成组件缩略图。")
                    .to_owned()
            })
        })
        .collect()
}

// Return the next set separately, so a failed IPC send is retried without
// assuming any of the new drawings have reached the WebView.
pub(super) fn attach(
    state: &mut Value,
    sent: &BTreeSet<String>,
    reset: bool,
) -> Res<BTreeSet<String>> {
    let previews = state["proposals"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| &p["preview"]);
    let needed: BTreeSet<_> = iter::once(&state["doc"])
        .chain(previews)
        .flat_map(|doc| doc["nodes"].as_array().into_iter().flatten())
        .filter_map(|node| node["type"].as_str())
        .filter(|ty| ty.starts_with("core.lib-"))
        .map(str::to_owned)
        .collect();
    if !reset && *sent == needed {
        return Ok(needed);
    }

    let empty = BTreeSet::new();
    let previous = if reset { &empty } else { sent };
    let mut delta = json!({"drop":previous.difference(&needed).collect::<Vec<_>>()});
    let added = needed
        .difference(previous)
        .map(|key| {
            scidraw_geometry::stencil_source(key)
                .map(Value::String)
                .ok_or_else(|| format!("找不到组件图形 {key}。"))
        })
        .collect::<Res<Vec<_>>>()?;
    delta["add"] = Value::Array(added);
    if reset {
        delta["reset"] = Value::Bool(true);
    }
    state["stencilDelta"] = delta;
    Ok(needed)
}

// Deliver a PNG once per visible digest, including any before/after views.
// Pixels must never flow back through the WASM document on each pointer event.
pub(super) fn attach_photos(
    state: &mut Value,
    sent: &BTreeSet<String>,
    reset: bool,
) -> Res<BTreeSet<String>> {
    let mut next = BTreeSet::new();
    let mut add = serde_json::Map::new();
    let mut visit = |doc: &mut Value| -> Res<()> {
        if let Some(nodes) = doc.get_mut("nodes").and_then(Value::as_array_mut) {
            for n in nodes.iter_mut().filter(|n| n["type"] == "core.photo") {
                let data = n
                    .as_object_mut()
                    .unwrap()
                    .remove("photoData")
                    .ok_or("照片像素缺失")?;
                let key = n["params"]["key"].as_str().ok_or("照片标识缺失")?;
                if next.insert(key.to_owned()) && (reset || !sent.contains(key)) {
                    add.insert(key.to_owned(), data);
                }
            }
        }
        Ok(())
    };
    visit(&mut state["doc"])?;
    if let Some(list) = state.get_mut("proposals").and_then(Value::as_array_mut) {
        for entry in list {
            visit(&mut entry["preview"])?;
        }
    }
    if reset || &next != sent {
        state["photoDelta"] =
            json!({"reset":reset,"drop":sent.difference(&next).collect::<Vec<_>>(),"add":add});
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "core.lib-diamond";
    const B: &str = "core.lib-pill";

    #[test]
    fn sync_includes_previews_and_replays_only_on_reset() {
        let snapshot = json!({
            "doc":{"nodes":[{"type":A},{"type":A},{"type":"core.shape"}]},
            "catalog":[{"type":"core.lib-round-rect"}],
            "proposals":[{"preview":null},{"preview":{"nodes":[{"type":B},{"type":A}]}}]
        });
        let mut first = snapshot.clone();
        let sent = attach(&mut first, &BTreeSet::new(), true).unwrap();
        let a = scidraw_geometry::stencil_source(A).unwrap();
        let b = scidraw_geometry::stencil_source(B).unwrap();
        assert_eq!(
            first["stencilDelta"],
            json!({"reset":true,"add":[a,b],"drop":[]})
        );
        assert_eq!(first["doc"], snapshot["doc"]);
        assert_eq!(first["proposals"], snapshot["proposals"]);

        let mut unchanged = snapshot.clone();
        assert_eq!(attach(&mut unchanged, &sent, false).unwrap(), sent);
        assert_eq!(unchanged, snapshot);
        let mut reconnect = snapshot;
        assert_eq!(attach(&mut reconnect, &sent, true).unwrap(), sent);
        assert_eq!(reconnect, first);

        let mut cancelled = json!({"doc":first["doc"],"proposals":[]});
        let sent = attach(&mut cancelled, &sent, false).unwrap();
        assert_eq!(cancelled["stencilDelta"], json!({"drop":[B],"add":[]}));
        let mut changed = json!({"doc":{"nodes":[{"type":B}]}});
        let sent = attach(&mut changed, &sent, false).unwrap();
        assert_eq!(changed["stencilDelta"], json!({"drop":[A],"add":[b]}));
        let mut blank = json!({"doc":{"nodes":[]}});
        assert!(attach(&mut blank, &sent, true).unwrap().is_empty());
        assert_eq!(
            blank["stencilDelta"],
            json!({"reset":true,"drop":[],"add":[]})
        );
    }

    #[test]
    fn thumbnail_batch_preserves_order_and_limits_work() {
        let keys = [B.to_owned(), A.to_owned(), B.to_owned()];
        let batch = thumbnails(&keys).unwrap();
        assert_eq!(batch[0], scidraw_geometry::thumbnail(B).unwrap());
        assert_eq!(batch[1], scidraw_geometry::thumbnail(A).unwrap());
        assert_eq!(batch[2], batch[0]);
        assert!(thumbnails(&vec![A.to_owned(); 65]).is_err());
        assert!(thumbnails(&[]).unwrap().is_empty());
    }
}

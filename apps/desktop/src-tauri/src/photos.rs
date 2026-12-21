//! Prepare upright pixels off the main thread and keep their full contents
//! on the host. UI edits and transactions carry only small annotation values.
use crate::{language::Language, Res};
use scidraw_archive::{digest, photo};
use scidraw_geometry as g;
use scidraw_rendering::raster;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

#[derive(Default, Clone)]
pub struct Photos(Arc<Mutex<Option<Asset>>>);
struct Asset {
    id: Option<String>,
    params: Value,
    data: String,
    size: usize,
}
fn message(e: Value) -> String {
    e["message"].as_str().unwrap_or("请核对照片设置").to_owned()
}
impl Photos {
    pub fn prepare(&self, bytes: &[u8], r: &Value) -> Res<Value> {
        if bytes.starts_with(b"%PDF-") {
            return Err("请使用 PNG、JPEG、TIFF、HEIC 或 WebP 照片".into());
        }
        let page = r["page"].as_u64().ok_or("请指定要使用的图片")? as usize;
        let limit = r["limit"]
            .as_u64()
            .filter(|n| matches!(n, 4096 | 3072 | 2048 | 1536 | 1024 | 768))
            .ok_or("请选择嵌入尺寸")? as usize;
        let img = raster::read(bytes, page, raster::FULL, limit)?;
        let png = photo::strip_metadata(&img.png()?)?;
        if png.len() > photo::MAX_BYTES {
            return Err(format!(
                "转换后的 PNG 为 {:.1} MiB，超过单张 6 MiB。请降低嵌入尺寸，原图标定不变。",
                png.len() as f64 / 1048576.
            ));
        }
        let params =
            json!({"key":digest(&png),"original":img.source,"pixels":[img.width,img.height]});
        photo::verify(&png, &params)?;
        self.store(None, params, &png)
    }
    fn store(&self, id: Option<String>, params: Value, bytes: &[u8]) -> Res<Value> {
        let result = json!({"key":params["key"],"original":params["original"],"pixels":params["pixels"],"bytes":bytes.len()});
        *self.0.lock().map_err(|_| "照片缓存不可用")? = Some(Asset {
            id,
            params,
            data: photo::encode(bytes),
            size: bytes.len(),
        });
        Ok(result)
    }
    pub fn existing(doc: &Value, r: &Value) -> Res<(crate::media::Source, Value)> {
        let node = lookup(doc, &r["id"])?;
        let p = &node["params"];
        let bytes = photo::bytes(&node["photoData"], p)?;
        let source = crate::media::Source::new(bytes);
        let mut result = source.photos.store(
            Some(r["id"].as_str().unwrap().to_string()),
            p.clone(),
            &source.bytes,
        )?;
        result["ticket"] = source.id.clone().into();
        Ok((source, result))
    }
    pub fn draft(
        &self,
        doc: &Value,
        request: &Value,
        apply: bool,
        language: Language,
    ) -> Res<Value> {
        let cache = self.0.lock().map_err(|_| "照片缓存不可用")?;
        let asset = cache
            .as_ref()
            .filter(|a| {
                a.params["key"] == request["key"] && a.id.as_deref() == request["id"].as_str()
            })
            .ok_or("图片已变化，请重新预览。")?;
        let mut params = request["settings"].clone();
        g::keys(&params, "tone scale inset marks").map_err(message)?;
        for k in ["key", "original", "pixels"] {
            params[k] = asset.params[k].clone();
        }
        let original = &params["original"];
        let ratio = original[0].as_f64().unwrap() / original[1].as_f64().unwrap();
        let b = &doc["boards"][0];
        let bw = b["widthMm"].as_f64().ok_or("画板尺寸无效")?;
        let bh = b["heightMm"].as_f64().ok_or("画板尺寸无效")?;
        let current = request["current"] == true;
        let mut node = g::make_node(
            g::get("core.photo").unwrap(),
            &json!([0, 0]),
            &params,
            "image",
            "photo",
        )
        .map_err(message)?;
        let title = language.tr("实验照片");
        node["name"] = title.into();
        let (w, h) = if asset.id.is_some() {
            let old = lookup(doc, &request["id"])?;
            node["overrides"] = old["overrides"].clone();
            let f = &old["frameMm"];
            (f["w"].as_f64().unwrap(), f["h"].as_f64().unwrap())
        } else {
            let (mw, mh) = if current {
                ((bw - 8.).min(148.), (bh - 8.).min(120.))
            } else {
                (148., 156.)
            };
            let w = mw.min(mh * ratio);
            (g::round(w), g::round(w / ratio))
        };
        node["frameMm"]["w"] = w.into();
        node["frameMm"]["h"] = h.into();
        g::photo::validate(&node).map_err(message)?;
        let width = w.min(h * ratio);
        let ppi = params["pixels"][0].as_f64().unwrap() * 25.4 / width;
        let factor = params["inset"]["zoom"].as_f64();
        let mut board = json!({"boards":[{"id":"photo","profile":"photo","widthMm":w,"heightMm":h}],
            "nodes":[node],"edges":[],"order":["image"]});
        if !apply {
            return Ok(
                json!({"board":board,"ppi":ppi,"zoomPpi":factor.map(|z|ppi/z),"bytes":asset.size}),
            );
        }
        let revision = &request["revision"];
        if let Some(id) = &asset.id {
            return Ok(
                json!({"action":"edit","revision":revision,"label":"调整实验照片","ops":[
                {"op":"node.setParams","id":id,"patch":params}]}),
            );
        }
        if current {
            return Ok(
                json!({"action":"edit","revision":revision,"label":"插入实验照片","ops":[
                {"op":"node.create","type":"core.photo","params":params,"photoData":asset.data,"atMm":[(bw-w)/2.,(bh-h)/2.],"bind":"$image"},
                {"op":"node.resize","id":"$image","patch":{"w":w,"h":h}}]}),
            );
        }
        board["boards"][0]["widthMm"] = (w + 8.).into();
        board["boards"][0]["heightMm"] = (h + 8.).into();
        board["nodes"][0]["frameMm"]["x"] = 4.into();
        board["nodes"][0]["frameMm"]["y"] = 4.into();
        board["nodes"][0]["photoData"] = asset.data.clone().into();
        Ok(
            json!({"action":"page","id":request["pageId"],"revision":revision,"kind":"import","sheets":[{"name":title,"content":board}]}),
        )
    }
}
fn lookup<'a>(doc: &'a Value, id: &Value) -> Res<&'a Value> {
    let node = doc["nodes"]
        .as_array()
        .and_then(|nodes| {
            nodes
                .iter()
                .find(|n| n["type"] == "core.photo" && &n["id"] == id)
        })
        .ok_or("照片已移除")?;
    if node["locks"]["params"] == true {
        return Err("请先解锁照片参数".into());
    }
    Ok(node)
}

// A synthetic fluorescence-like reference with asymmetric landmarks gives
// direction-sensitive tests without ever reading personal experiment data.
#[cfg(any(test, debug_assertions))]
pub fn example() -> Res<Vec<u8>> {
    let mut parts = vec![json!({"kind":"rect","x":0,"y":0,"w":120,"h":80,"fill":"#0A1825"})];
    let mut seed = 1367u32;
    let mut rand = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as f64 / u32::MAX as f64
    };
    for i in 0..110 {
        let x = rand() * 120.;
        let y = rand() * 80.;
        let r = 1.2 + rand() * 3.8;
        let a = rand() * 0.35 + 0.6;
        let colors = if i % 5 == 0 {
            ["#392B32", "#B96149", "#EF9052", "#FFDA83"]
        } else {
            ["#0C444A", "#137167", "#1EA387", "#8CE1B8"]
        };
        for (j, f) in [1., 0.9, 0.79, 0.48].into_iter().enumerate() {
            let dd = r * f;
            parts.push(json!({"kind":"ellipse","x":x-dd,"y":y-dd*a,"w":dd*2.,"h":dd*a*2.,"fill":colors[j]}));
        }
        parts.push(json!({"kind":"ellipse","x":x-r*0.3,"y":y-r*0.3,"w":r*0.48,"h":r*0.38,"fill":"#194459"}));
    }
    #[cfg(test)]
    parts.push(json!({"kind":"rect","x":0,"y":0,"w":9,"h":8,"fill":"#FFFFFF"}));
    scidraw_rendering::render(&json!({"width":120,"height":80,"parts":parts}), "png", 300)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::Workspace;
    use scidraw_rendering as render;
    use std::{collections::BTreeSet, path::PathBuf};
    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn scaled_inset_keeps_orientation_assets_and_original_data() -> Res<()> {
        let temp =
            Temp(std::env::temp_dir().join(format!("scidraw-photos-{}", uuid::Uuid::new_v4())));
        let mut work = Workspace::new(&temp.0)?;
        let src = crate::media::Source::new(example()?);
        let prepared = src
            .photos
            .prepare(&src.bytes, &json!({"page":1,"limit":1024}))?;
        assert_eq!(prepared["pixels"][0], 1024);
        assert_eq!(prepared["original"][0], 1417);
        let mut r = json!({"key":prepared["key"],"revision":work.revision(),"pageId":work.active_page_id(),
           "settings":{"tone":"light","scale":{"perPixel":0.5,"length":100,"unit":"µm","corner":"bl"},
             "inset":{"crop":[0.,0.,0.18,0.2],"zoom":2.,"corner":"br"},
             "marks":[{"x":0.5,"y":0.4,"side":"right","text":"A"}]}});
        let preview = src
            .photos
            .draft(work.active_document(), &r, false, Language("zh-CN"))?;
        assert!(preview["board"]["nodes"][0].get("photoData").is_none());
        let apply = src
            .photos
            .draft(work.active_document(), &r, true, Language("zh-CN"))?;
        work.call(apply)?;
        let doc = work.doc();
        let node = &doc["nodes"][0];
        assert_eq!(node["type"], "core.photo");
        let scene = g::scene(&doc).unwrap();
        let proof = render::preflight(&scene, &json!({"format":"pdf","minPpi":150}))?;
        assert!(proof["issues"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "LOW_PHOTO_PPI"
                && w["message"].as_str().unwrap().contains("放大图")));
        for format in ["pdf", "png", "svg"] {
            let bytes = render::render(&scene, format, 300)?;
            if format == "svg" {
                let xml = String::from_utf8(bytes).unwrap();
                assert_eq!(xml.matches("data:image/png;base64,").count(), 1);
                assert!(xml.contains("100 µm") && xml.contains("viewBox=\"0 0 0.18 0.2\""));
                continue;
            }
            let img = raster::read(&bytes, 1, raster::FULL, 1800)?;
            let gray = img.gray()?;
            let (w, h) = (
                doc["boards"][0]["widthMm"].as_f64().unwrap(),
                doc["boards"][0]["heightMm"].as_f64().unwrap(),
            );
            let read = |x: f64, y: f64| {
                let i = ((x * (w - 8.) + 4.) * img.width as f64 / w).round() as usize;
                let j = ((y * (h - 8.) + 4.) * img.height as f64 / h).round() as usize;
                gray[j * img.width + i]
            };
            assert!(
                read(0.03, 0.05) > 240 && read(0.03, 0.65) < 240,
                "{format} original orientation"
            );
            assert!(
                read(0.72, 0.70) > 240 && read(0.91, 0.86) < 240,
                "{format} inset orientation"
            );
        }
        work.call(json!({"action":"select","ids":[node["id"]]}))?;
        work.call(json!({"action":"bridge","enabled":true}))?;
        let client = "photo-privacy-test";
        let context = json!({"action":"remote","client":client,"tool":"context","args":{}});
        assert_eq!(work.call(context.clone())?["code"], "PAIRING_REQUIRED");
        work.call(json!({"action":"allow","client":client,"mode":"redraw"}))?;
        let ctx = work.call(context)?;
        for result in [
            ctx.clone(),
            work.call(json!({"action":"remote","client":client,"tool":"read","args":{}}))?,
        ] {
            let value = result.to_string();
            assert!(
                value.len() < 4096
                    && !value.contains("photoData")
                    && !value.contains("iVBORw0KGgo")
            );
        }
        let attempt=work.call(json!({"action":"remote","client":client,"tool":"change","args":{
            "apiVersion":1,"requestId":"scalechange","documentId":ctx["documentId"],"baseRevision":ctx["revision"],
            "scope":ctx["scope"],"mode":"preview","ops":[{"op":"node.setParams","id":node["id"],"patch":{"scale":null}}]}}))?;
        assert_eq!(attempt["code"], "SCOPE_DENIED", "{attempt}");
        assert_eq!(work.doc(), doc);
        work.call(json!({"action":"bridge","enabled":false}))?;
        let style = work.call(json!({"action":"styleSample","id":node["id"]}))?;
        assert_eq!(style["accent"], "#FFFFFF");
        assert_eq!(style["size"], 8.5);
        work.call(json!({"action":"edit","revision":work.revision(),"label":"颜色","ops":[{"op":"style.brush","ids":[node["id"]],"style":{"accent":"#3366CC"}}]}))?;
        assert_eq!(work.doc()["nodes"][0]["params"], node["params"]);
        assert_eq!(work.doc()["nodes"][0]["overrides"]["accent"], "#3366CC");
        work.call(json!({"action":"undo"}))?;
        let mut sent = work.state()?;
        let keys = crate::stencils::attach_photos(&mut sent, &BTreeSet::new(), true)?;
        assert_eq!(keys.len(), 1);
        assert!(sent["doc"]["nodes"][0].get("photoData").is_none());
        let mut second = work.state()?;
        crate::stencils::attach_photos(&mut second, &keys, false)?;
        assert!(second.get("photoDelta").is_none() && !second.to_string().contains("photoData"));
        let (editor, params) = Photos::existing(work.active_document(), &json!({"id":node["id"]}))?;
        r["key"] = params["key"].clone();
        r["id"] = node["id"].clone();
        r["revision"] = work.revision().into();
        r["settings"]["scale"]["length"] = 80.into();
        work.call(
            editor
                .photos
                .draft(work.active_document(), &r, true, Language("zh-CN"))?,
        )?;
        assert_eq!(work.doc()["nodes"][0]["params"]["scale"]["length"], 80);
        work.call(json!({"action":"undo"}))?;
        assert_eq!(work.doc()["nodes"][0], *node);
        work.call(
            json!({"action":"page","kind":"duplicate","revision":work.revision(),"name":"第二份"}),
        )?;
        let path = temp.0.join("images.scidraw");
        let before = work.doc();
        work.save(&path)?;
        let mut files = scidraw_archive::unpack(&std::fs::read(&path).unwrap())?;
        assert_eq!(files.keys().filter(|s| s.starts_with("media/")).count(), 1);
        assert!(!std::str::from_utf8(&files["document.json"])
            .unwrap()
            .contains("photoData"));
        let corrupt = files
            .iter_mut()
            .find(|(k, _)| k.starts_with("media/"))
            .unwrap()
            .1;
        corrupt[100] ^= 1;
        assert!(scidraw_storage::decode(&scidraw_archive::pack(&files)?).is_err());
        work.open(&path)?;
        assert_eq!(work.doc(), before);
        r["id"] = Value::Null;
        r["revision"] = work.revision().into();
        r["current"] = true.into();
        let command = src
            .photos
            .draft(work.active_document(), &r, true, Language("zh-CN"))?;
        work.call(command)?;
        assert_eq!(work.doc()["nodes"].as_array().unwrap().len(), 2);
        assert_eq!(work.doc()["nodes"][1]["photoData"], node["photoData"]);
        Ok(())
    }
}

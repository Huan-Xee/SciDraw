//! One user-picked document, scoped to the open panel. Requests carry a
//! random handle, never a path. Native decoding and OCR run off the UI thread.
use crate::{paper, vision, Res};
use base64::{engine::general_purpose::STANDARD, Engine};
use scidraw_rendering::raster::{self, Raster};
use serde_json::{json, Value};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone)]
pub struct Source {
    pub id: String,
    pub(super) bytes: Arc<Vec<u8>>,
    pub photos: crate::photos::Photos,
    pub format: Option<String>,
    #[cfg(windows)]
    paper: bool,
}
impl Source {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            bytes: Arc::new(bytes),
            format: None,
            photos: Default::default(),
            #[cfg(windows)]
            paper: false,
        }
    }
    #[cfg(windows)]
    pub fn paper(bytes: Vec<u8>) -> Self {
        Self {
            paper: true,
            ..Self::new(bytes)
        }
    }
    #[cfg(windows)]
    pub fn is_paper(&self) -> bool {
        self.paper
    }
    fn image(&self, request: &Value, limit: usize) -> Res<Raster> {
        if request["ticket"] != self.id {
            return Err("图片已切换，请重新打开。".into());
        }
        let page = request["page"]
            .as_u64()
            .filter(|&p| p >= 1)
            .ok_or("请填写正确的页码")?;
        let crop = if request["kind"] == "preview" {
            raster::FULL
        } else {
            serde_json::from_value(request["crop"].clone()).map_err(|_| "框选区域无效")?
        };
        raster::read(&self.bytes, page as usize, crop, limit)
    }
    pub fn read(&self, request: &Value) -> Res<Value> {
        #[cfg(windows)]
        if self.paper {
            // This one-shot PDF cannot be reused as an OCR, photo or model input.
            if request["ticket"] != self.id || request["kind"] != "paper" {
                return Err("无法读取 PDF。".into());
            }
            return paper::extract(&self.bytes);
        }
        if let Some(format) = &self.format {
            if request["kind"] != "table" || request["ticket"] != self.id {
                return Err("请重新打开表格。".into());
            }
            let index = request["sheet"].as_u64().ok_or("请选择工作表。")?;
            return scidraw_data::read(&self.bytes, format, index as usize);
        }
        match request["kind"].as_str() {
            Some("preparePhoto") if request["ticket"] == self.id => {
                self.photos.prepare(&self.bytes, request)
            }
            Some("preview") => {
                let img = self.image(request, 1280)?;
                let (format, data) = if request["photo"] == true {
                    ("png", STANDARD.encode(img.png()?))
                } else {
                    ("jpeg", STANDARD.encode(img.jpeg()?))
                };
                Ok(
                    json!({"page":request["page"],"pages":img.pages,"source":img.source,
                   "width":img.width,"height":img.height,"url":format!("data:image/{format};base64,{data}")}),
                )
            }
            Some("ocr") => {
                let img = self.image(request, 2000)?;
                let language = |key: &str| {
                    request[key]
                        .as_str()
                        .and_then(crate::language::Language::parse)
                        .unwrap_or(crate::language::Language("zh-CN"))
                };
                let mut result = vision::extract(
                    &img,
                    language("recognitionLanguage"),
                    language("uiLanguage"),
                )?;
                result["width"] = img.width.into();
                result["height"] = img.height.into();
                Ok(result)
            }
            Some("model") => {
                let img = self.image(request, 1800)?;
                Ok(Value::String(format!(
                    "data:image/png;base64,{}",
                    STANDARD.encode(img.png()?)
                )))
            }
            _ => Err("未知的图片操作。".into()),
        }
    }
}
pub async fn run(source: Source, mut request: Value) -> Res<Value> {
    let model = request["kind"] == "model";
    let port = request["port"]
        .as_u64()
        .and_then(|p| u16::try_from(p).ok())
        .unwrap_or_default();
    let name = request["model"].take();
    let prompt = request["prompt"].take();
    // Bound decoded memory even if a page selector issues several rapid requests.
    static DECODING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let answer = tauri::async_runtime::spawn_blocking(move || {
        let _guard = DECODING.lock().map_err(|_| "无法初始化图片处理。")?;
        source.read(&request)
    })
    .await
    .map_err(|_| "无法完成图片处理。")??;
    if !model {
        return Ok(answer);
    }
    let content =
        json!([{"type":"text","text":prompt},{"type":"image_url","image_url":{"url":answer}}]);
    paper::complete(port, name.as_str().unwrap_or_default(), content)
        .await
        .map(Value::String)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    fn paper_ticket_only_reads_text() {
        let input = include_bytes!("../../../../docs/verification/rust/handoff.pdf");
        let src = Source::paper(input.to_vec());
        for kind in ["preview", "ocr", "model", "preparePhoto", "table"] {
            assert!(src
                .read(&json!({"kind":kind,"ticket":src.id,"page":1}))
                .is_err());
        }
        assert!(src.read(&json!({"kind":"paper","ticket":"stale"})).is_err());
        let text = src.read(&json!({"kind":"paper","ticket":src.id})).unwrap();
        assert_eq!(text["pages"], 1);
        assert_eq!(text["truncated"], false);
        assert!(text["text"]
            .as_str()
            .unwrap()
            .contains("Multi-origin forecasting"));
    }
    #[test]
    fn local_model_gets_only_the_selected_pixels() {
        let src = Source::new(vision::example("png", crate::language::Language("en")).unwrap());
        let mut req = json!({"page":1,"kind":"model","ticket":src.id,"crop":[0.,0.,0.5,1.]});
        let data = src.read(&req).unwrap();
        let decoded = STANDARD
            .decode(
                data.as_str()
                    .unwrap()
                    .strip_prefix("data:image/png;base64,")
                    .unwrap(),
            )
            .unwrap();
        let img = raster::read(&decoded, 1, raster::FULL, 2000).unwrap();
        assert_eq!(img.width, 922); // 1843 original pixels, rounded at the half-way boundary
        assert_eq!(img.height, 496);
        req["ticket"] = "old".into();
        assert!(src.read(&req).is_err());
    }
}

use super::*;

fn measured_scene(doc: &Value) -> Res<Value> {
    let mut scene = scidraw_geometry::scene(doc).map_err(|e| {
        e["message"]
            .as_str()
            .unwrap_or("无法测量当前图稿")
            .to_owned()
    })?;
    scene["boardId"] = doc["boards"][0]["id"].clone();
    let formulas = doc["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| {
            n["type"] == "core.math"
                && n["params"]["tex"]["paths"]
                    .as_array()
                    .is_some_and(|p| !p.is_empty())
        })
        .map(|n| json!({"id":n["id"], "size":n["overrides"]["size"].as_f64().unwrap_or(8.)}))
        .collect::<Vec<_>>();
    scene["formulaOutlines"] = json!(formulas);
    Ok(scene)
}
fn preview(doc: &Value) -> Res<Value> {
    let scene = measured_scene(doc)?;
    let stats = scidraw_rendering::print_metrics(&scene)?;
    let bytes = scidraw_rendering::render(&scene, "svg", 300)?;
    let svg = String::from_utf8(bytes).map_err(|_| "无法生成预览。")?;
    Ok(json!({"svg":svg,"metrics":stats,"width":scene["width"],"height":scene["height"]}))
}

impl Desktop {
    pub(super) fn create_template(&mut self, app: &AppHandle, m: &Value) -> Res<()> {
        let state = self.work.call(json!({"action":"state"}))?;
        if state["selected"] != m["ids"]
            || state["doc"]["revision"] != m["revision"]
            || m["pageId"] != self.work.active_page_id()
        {
            return Err("选区或画板已变化，请重新创建。".into());
        }
        let data = scidraw_packages::create_template(&state["doc"], &m["ids"], &m["spec"])?;
        match m["mode"].as_str() {
            Some("install") => {
                self.work.install(&data)?;
                self.publish(app, "installed")?;
                emit(app, "toast", json!("模板已添加，可从组件库反复拖入。"));
            }
            Some("export") if !self.testing => {
                let name = m["spec"]["name"]
                    .as_str()
                    .unwrap_or_else(|| self.prefs.language.tr("模板"))
                    .chars()
                    .take(56)
                    .collect::<String>()
                    .replace(['/', ':'], "-");
                if let Some(p) = invoke(
                    "destination",
                    json!({"language":self.prefs.language,"ext":"scidrawpack","name":format!("{name}.scidrawpack")}),
                )?
                .as_str()
                {
                    let path = Path::new(p);
                    storage::save(path, &data, storage::existing(path)?.as_deref())?;
                    emit(app, "toast", json!(format!("已导出 {}", filename(path))));
                }
            }
            _ => return Err("未知的模板操作。".into()),
        }
        Ok(())
    }
    pub(super) fn save_drawio(&mut self, app: &AppHandle) -> Res<()> {
        let bytes = scidraw_interop::drawio(&self.work.doc())?;
        if let Some(path) = self.destination("drawio")? {
            storage::save(&path, &bytes, storage::existing(&path)?.as_deref())?;
            emit(app, "exported", json!(filename(&path)));
        }
        Ok(())
    }
    pub fn ensure_context(&self, r: &Value) -> Res<()> {
        if !self.ready
            || r["pageId"] != self.work.active_page_id()
            || r["revision"] != self.work.revision()
            || r["documentId"] != self.work.active_document()["documentId"]
        {
            return Err("图稿已变化，请关闭面板后重试。".into());
        }
        Ok(())
    }
    pub(super) fn photo_action(&self, r: &Value, apply: bool) -> Res<Value> {
        self.ensure_context(r)?;
        self.media
            .as_ref()
            .filter(|s| s.id == r["ticket"])
            .ok_or("照片已变化，请重新预览。")?
            .photos
            .draft(self.work.active_document(), r, apply, self.prefs.language)
    }
    pub fn workshop(&mut self, mut r: Value) -> Res<Value> {
        if r["kind"] == "colorStop" {
            if self
                .sampler
                .as_ref()
                .is_some_and(|(id, _)| r["token"] == *id)
            {
                self.sampler = None;
            }
            return Ok(Value::Null);
        }
        self.ensure_context(&r)?;
        let mut result = match r["kind"].as_str().unwrap_or_default() {
            "tableOpen" => {
                let (bytes, format) = if self.testing {
                    #[cfg(debug_assertions)]
                    {
                        (
                            include_bytes!("../../../../resources/examples/measurements.xlsx")
                                .to_vec(),
                            "xlsx".to_owned(),
                        )
                    }
                    #[cfg(not(debug_assertions))]
                    {
                        return Err("未启用测试数据".into());
                    }
                } else {
                    let Some(path) = self.choose("table")? else {
                        return Ok(Value::Null);
                    };
                    let ext = path
                        .extension()
                        .and_then(|v| v.to_str())
                        .unwrap_or_default()
                        .to_ascii_lowercase();
                    (storage::read(&path)?, ext)
                };
                let mut source = crate::media::Source::new(bytes);
                source.format = Some(format);
                let id = source.id.clone();
                self.media = Some(source);
                return Ok(json!({"ticket":id}));
            }
            "tablePaste" => {
                return scidraw_data::read(
                    r["source"].as_str().unwrap_or_default().as_bytes(),
                    "csv",
                    0,
                )
            }
            "chart" => crate::charts::draft(self.work.active_document(), &r, self.prefs.language)?,
            "photoExisting" => {
                let (source, reply) =
                    crate::photos::Photos::existing(self.work.active_document(), &r)?;
                self.media = Some(source);
                return Ok(reply);
            }
            "photoDraft" => return self.photo_action(&r, false),
            "mediaOpen" => {
                let bytes = if self.testing {
                    #[cfg(debug_assertions)]
                    {
                        if r["photo"] == true {
                            crate::photos::example()?
                        } else {
                            let language = if crate::qa::languages() {
                                self.prefs.language
                            } else {
                                Language("en")
                            };
                            crate::vision::example("pdf", language)?
                        }
                    }
                    #[cfg(not(debug_assertions))]
                    {
                        return Err("未启用测试数据".into());
                    }
                } else {
                    let Some(path) = self.choose(if r["photo"] == true {
                        "photo"
                    } else {
                        "figure"
                    })?
                    else {
                        return Ok(Value::Null);
                    };
                    storage::read(&path)?
                };
                let src = crate::media::Source::new(bytes);
                let ticket = src.id.clone();
                self.media = Some(src);
                return Ok(json!({"ticket":ticket}));
            }
            "versions" => return self.work.versions(),
            "checkpoint" => {
                let key = self
                    .work
                    .mark_version(r["name"].as_str().unwrap_or_default())?;
                return Ok(json!({"key":key,"entries":self.work.versions()?}));
            }
            "versionPreview" => {
                let doc = self
                    .work
                    .read_version(r["key"].as_str().ok_or("请选择版本")?)?;
                let page = r["index"].as_u64().unwrap_or(0) as usize;
                let sheets = doc["pages"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                let names = sheets.iter().map(|p| p["name"].clone()).collect::<Vec<_>>();
                let content = sheets
                    .get(page)
                    .and_then(|p| p.get("content"))
                    .unwrap_or(&doc);
                return Ok(json!({"title":doc["title"],"preview":preview(content)?,"pages":names}));
            }
            "colorStart" => {
                self.sampler = None;
                let token = uuid::Uuid::new_v4().to_string();
                self.sampler = Some((
                    token.clone(),
                    scidraw_rendering::Colors::render(&measured_scene(
                        self.work.active_document(),
                    )?)?,
                ));
                return Ok(token.into());
            }
            "colorAt" => {
                let Some((_, map)) = self.sampler.as_ref().filter(|(id, _)| r["token"] == *id)
                else {
                    return Ok(Value::Null);
                };
                return Ok(json!(map.sample([
                    r["point"][0].as_f64().unwrap_or(-1.),
                    r["point"][1].as_f64().unwrap_or(-1.)
                ])));
            }
            "styleSample" => return self.work.call(json!({"action":"styleSample","id":r["id"]})),
            "panels" => scidraw_document::panels::compose(&self.work.doc(), &r["spec"])?,
            "check" => {
                let scene = measured_scene(self.work.active_document())?;
                return scidraw_rendering::preflight(&scene, &r["profile"]);
            }
            "original" => return preview(self.work.active_document()),
            "draft" => {
                return preview(
                    &self
                        .work
                        .call(json!({"action":"draft","ops":r["ops"].take()}))?,
                )
            }
            #[cfg(windows)]
            "paper" => {
                let bytes = if self.testing {
                    #[cfg(debug_assertions)]
                    {
                        include_bytes!("../../../../docs/verification/rust/handoff.pdf").to_vec()
                    }
                    #[cfg(not(debug_assertions))]
                    {
                        return Err("未启用测试数据".into());
                    }
                } else {
                    let Some(path) = self.choose("pdf")? else {
                        return Ok(Value::Null);
                    };
                    storage::read(&path)?
                };
                let source = crate::media::Source::paper(bytes);
                let reply = json!({"ticket":source.id});
                self.media = Some(source);
                return Ok(reply);
            }
            #[cfg(target_os = "macos")]
            "paper" if !self.testing => {
                let Some(path) = self.choose("pdf")? else {
                    return Ok(Value::Null);
                };
                return crate::paper::extract(&storage::read(&path)?);
            }
            "import" => {
                let format = r["format"].as_str().unwrap_or("auto");
                if let Some(source) = r["source"].as_str() {
                    scidraw_interop::import(source.as_bytes(), format)?
                } else if !self.testing && matches!(format, "svg" | "drawio" | "xml") {
                    let Some(path) = self.choose(format)? else {
                        return Ok(Value::Null);
                    };
                    scidraw_interop::import(&storage::read(&path)?, format)?
                } else {
                    return Err("请选择 SVG、draw.io 或 XML 图稿。".into());
                }
            }
            "outline" => {
                return crate::diagram::outline(
                    r["text"].as_str().unwrap_or_default(),
                    r["mode"].as_str().unwrap_or("flow"),
                    self.prefs.language,
                )
                .map(Value::String)
            }
            "diagram" => crate::diagram::generate(
                r["source"].as_str().unwrap_or_default(),
                r["mode"].as_str().unwrap_or("flow"),
                self.prefs.language,
            )?,
            _ => return Err("无效的科研工具操作。".into()),
        };
        result["preview"] = preview(&result["pages"][0]["content"])?;
        Ok(result)
    }
}

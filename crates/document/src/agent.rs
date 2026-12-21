//! Access checks shared by desktop-only agent operations. A document grant
//! never conveys a file capability by itself. The host holds the actual folder
//! descriptors and independently checks them against this pairing's serial.
use super::*;

impl<S: Services> Engine<S> {
    pub fn pairing(&self, client: &str) -> Option<u64> {
        self.sessions.get(client).map(|s| s.serial)
    }

    /// A replay can name the previous document after a successful create.
    /// Match the complete request and the current pairing before returning it.
    pub fn begin_transfer(
        &mut self,
        client: &str,
        tool: &str,
        args: &Value,
    ) -> Reply<Option<Value>> {
        self.expire(false);
        self.require_pairing(client)?;
        let grant = &self.sessions[client];
        if grant.version != self.selection_version {
            return Err(reject("SELECTION_CHANGED", "选区已变化，请重新配对"));
        }
        if tool != "preview" {
            if grant.mode != "apply" {
                return Err(denied("请在配对时单独授予此操作的权限。"));
            }
            let key = text(&args["requestId"]);
            if key.trim().is_empty()
                || key.encode_utf16().count() > 200
                || key.chars().any(char::is_control)
            {
                return Err(invalid("请求编号无效"));
            }
            if let Some(saved) = grant.receipt(key) {
                if saved.request != transfer_request(tool, args) {
                    return Err(reject("REQUEST_ID_REUSED", "请求编号已被其他内容使用"));
                }
                return Ok(Some(saved.result.clone()));
            }
        }
        if args["documentId"] != self.doc["documentId"] {
            return Err(denied("无权读取其他文档"));
        }
        if number(&args["revision"]) != Some(self.revision()) {
            let mut e = reject("REVISION_CONFLICT", "图稿已变化，请重新读取上下文。");
            e["currentRevision"] = self.revision().into();
            return Err(e);
        }
        if number(&args["selectionVersion"]) != Some(self.selection_version) {
            return Err(reject("SELECTION_CHANGED", "选区已变化，请重新配对"));
        }
        if self.busy {
            return Err(reject("OBJECT_BUSY", "正在手动调整对象"));
        }
        Ok(None)
    }

    /// Store small receipts only. Image bytes are never retained or journalled.
    pub fn finish_transfer(
        &mut self,
        client: &str,
        tool: &str,
        args: &Value,
        mut result: Value,
    ) -> Value {
        result["documentId"] = self.doc["documentId"].clone();
        result["revision"] = self.doc["revision"].clone();
        result["selectionVersion"] = self.selection_version.into();
        if tool != "preview" {
            result["requestId"] = args["requestId"].clone();
            if result["status"] == "committed" {
                if let Some(grant) = self.sessions.get_mut(client) {
                    grant.until = self.services.now_ms() + access::GRANT_MS;
                }
            }
            self.remember(client, transfer_request(tool, args), result.clone());
        }
        result
    }

    /// Build and validate privately before changing anything. Preserve only
    /// the originating identity, never earlier artwork or transaction receipts.
    pub fn create_draft(&mut self, client: &str, args: &Value) -> Reply {
        if !self.proposals.is_empty() {
            return Err(reject("OBJECT_BUSY", "请先处理已有的预览"));
        }
        let mut request = json!({});
        for (field, key) in [
            ("title", "title"),
            ("widthMm", "width"),
            ("heightMm", "height"),
        ] {
            if let Some(x) = args.get(field) {
                request[key] = x.clone();
            }
        }
        if let Some(t) = request.get("title").and_then(Value::as_str) {
            if t.trim().is_empty() || t.chars().any(char::is_control) {
                return Err(invalid("工程名称无效。"));
            }
        }
        let mut next = project::new_document(&self.catalog, &request, self.labels)?;
        if let Some(template) = args.get("templateType") {
            let descriptor = project::item(&self.catalog, text(template))
                .filter(|d| d["kind"] == "template")
                .ok_or_else(|| reject("PLUGIN_MISSING", "未找到模板"))?;
            for (i, name) in ["width", "height"].into_iter().enumerate() {
                if request.get(name).is_none() {
                    if let Some(mm) = descriptor["definition"]["boardMm"][i].as_f64() {
                        next["boards"][0][format!("{name}Mm")] = mm.max(10.).into();
                    }
                }
            }
            next = edit::build(
                &next,
                &self.catalog,
                &[json!({"op":"template.insert","type":template})],
                self.labels,
            )?
            .doc;
        }
        normalize_numbers(&mut next);
        let pages = self.parse_pages(&mut next, &self.catalog)?;
        let ids: Vec<String> = all(&next).map(|n| id(n).to_owned()).collect();
        let checks = self.preflight(&next, &ids)?;
        if !array(&checks["errors"]).is_empty() {
            return Err(reject("CHECK_FAILED", "图形预检未通过"));
        }
        let mut grant = self
            .sessions
            .remove(client)
            .ok_or_else(|| denied("连接请求已失效"))?;
        if self.services.try_journal(None, &next).is_err() {
            self.sessions.insert(client.to_owned(), grant);
            return Err(reject("FILE_ERROR", "工程无法保存，请检查容量和资源。"));
        }
        self.replace_document(next, pages, false);
        grant.ids = ids.clone();
        grant.version = self.selection_version;
        grant.allow_create = ids.is_empty();
        grant.requests.clear();
        self.sessions.insert(client.to_owned(), grant);
        Ok(
            json!({"status":"committed","committed":true,"board":self.doc["boards"][0],"objectIds":ids,
            "title":self.doc["title"],"checks":checks,"nextTool":"scidraw_context"}),
        )
    }

    /// Derive the image and map from the same restricted set. Do not crop
    /// pixels from a full screenshot: other objects can overlap the selection.
    pub fn preview_scene(&self, client: &str, args: &Value) -> Reply<(Value, Value)> {
        let grant = self
            .sessions
            .get(client)
            .ok_or_else(|| denied("连接请求已失效"))?;
        let mut allowed: HashSet<&str> = grant.ids.iter().map(String::as_str).collect();
        let doc = if let Some(key) = args.get("proposalId") {
            let p = self
                .proposals
                .iter()
                .find(|p| {
                    p.serial == grant.serial
                        && p.client == client
                        && p.request["requestId"] == *key
                        && p.revision == self.revision()
                        && p.version == self.selection_version
                        && self.services.now_ms() < p.expires
                })
                .ok_or_else(|| reject("STALE_PREVIEW", "预览已过期，请用新请求编号重新预览"))?;
            allowed.extend(p.plan.created.iter().map(String::as_str));
            &p.plan.doc
        } else {
            &self.doc
        };
        if let Some(wanted) = args.get("ids") {
            let requested: HashSet<_> = array(wanted).iter().map(text).collect();
            if !requested.is_subset(&allowed) {
                return Err(denied("访问超出授权"));
            }
            allowed.retain(|key| requested.contains(key));
        }
        let mut objects = Vec::new();
        for node in all(doc).filter(|n| allowed.contains(id(n))) {
            if node["type"] == "core.photo" {
                // Annotations can themselves contain pixels (magnified inset).
                return Err(denied("预览不包含实验照片，请只选择其他对象。"));
            }
            objects.push(if node.get("from").is_some() {
                json!({"id":node["id"],"points":node["points"]})
            } else {
                json!({"id":node["id"],"frameMm":node["frameMm"]})
            });
        }
        if objects.is_empty() {
            return Err(denied("没有可预览的授权对象。"));
        }
        let mut scene = scidraw_geometry::scene(doc)?;
        project::restrict_parts(&mut scene, allowed.into_iter());
        let map = json!({"board":doc["boards"][0],"objects":objects});
        if map.to_string().len() > 1024 * 1024 {
            return Err(invalid("预览过大，请缩小选择范围。"));
        }
        Ok((scene, map))
    }
}
fn transfer_request(tool: &str, args: &Value) -> Value {
    json!({"tool":tool,"requestId":args["requestId"],"args":args})
}

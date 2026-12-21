//! A grant is bound to one pairing and one selection. Reusing a client label
//! after disconnect cannot recover its receipts, drafts or undo rights.
use super::*;

pub(super) const GRANT_MS: u64 = 30 * 60 * 1000;
pub(super) const PREVIEW_MS: u64 = 5 * 60 * 1000;

pub(super) struct Receipt {
    pub request: Value,
    pub result: Value,
}

pub(super) struct Session {
    pub serial: u64,
    pub mode: String,
    pub ids: Vec<String>,
    pub version: u64,
    pub until: u64,
    pub allow_create: bool,
    pub requests: VecDeque<Receipt>,
}

impl Session {
    pub fn can_add(&self, doc: &Value) -> bool {
        self.allow_create
            && if self.mode == "redraw" {
                all(doc).any(|obj| self.includes(id(obj)))
            } else {
                all(doc).next().is_none()
            }
    }

    pub fn includes(&self, key: &str) -> bool {
        self.ids.iter().any(|x| x == key)
    }

    pub fn receipt(&self, key: &str) -> Option<&Receipt> {
        self.requests.iter().find(|r| r.request["requestId"] == key)
    }

    pub fn receipt_mut(&mut self, key: &str) -> Option<&mut Receipt> {
        self.requests
            .iter_mut()
            .find(|r| r.request["requestId"] == key)
    }

    pub fn filtered(&self, entry: &Value) -> Value {
        let mut diff = entry["diff"].clone();
        if let Some(fields) = diff.as_object_mut() {
            for field in fields.values_mut() {
                if let Some(ids) = field.as_array_mut() {
                    ids.retain(|x| self.includes(text(x)));
                }
            }
        }
        let author = if entry["author"] == "手动" {
            "human"
        } else {
            "agent"
        };
        json!({"transactionId":entry["transactionId"], "revision":entry["revision"], "author":author,"diff":diff})
    }
}

pub(super) struct Proposal {
    pub client: String,
    pub serial: u64,
    pub expires: u64,
    pub revision: u64,
    pub version: u64,
    pub request: Value,
    pub summary: Value,
    pub plan: Plan,
}

impl Proposal {
    pub fn request_id(&self) -> &str {
        text(&self.request["requestId"])
    }
}

impl<S: Services> Engine<S> {
    pub(super) fn disconnect(&mut self) {
        self.sessions.clear();
        self.pending.clear();
        self.proposals.clear();
    }

    pub(super) fn revoke(&mut self, client: &str) {
        self.sessions.remove(client);
        self.pending.retain(|x| x != client);
        self.proposals.retain(|p| p.client != client);
    }

    pub(super) fn allow(&mut self, client: &str, mode: &str) -> Reply<()> {
        if !self.enabled
            || !self.pending.iter().any(|k| k == client)
            || !matches!(mode, "read" | "preview" | "apply" | "redraw")
            || (mode == "redraw" && self.selected.is_empty())
        {
            return Err(invalid("连接请求已失效"));
        }
        self.pending.retain(|x| x != client);
        self.next_grant += 1;
        self.sessions.insert(
            client.to_owned(),
            Session {
                serial: self.next_grant,
                mode: mode.to_owned(),
                ids: self.selected.clone(),
                version: self.selection_version,
                until: self.services.now_ms() + GRANT_MS,
                allow_create: mode == "redraw"
                    || (mode != "read" && all(&self.doc).next().is_none()),
                requests: VecDeque::new(),
            },
        );
        Ok(())
    }

    pub(super) fn invalidate_previews(&mut self) {
        self.expire(true);
    }

    pub(super) fn expire(&mut self, catalog_changed: bool) {
        let now = self.services.now_ms();
        let revision = self.revision();
        self.sessions.retain(|_, s| now < s.until);
        self.proposals.retain(|p| {
            let Some(session) = self
                .sessions
                .get_mut(&p.client)
                .filter(|s| s.serial == p.serial)
            else {
                return false;
            };
            let Some(receipt) = session.receipt_mut(p.request_id()) else {
                return false;
            };
            let expired = catalog_changed || now >= p.expires;
            let message = if catalog_changed {
                "组件库已更新，请重新预览"
            } else if expired {
                "预览已过期，请用新请求编号重新预览"
            } else if p.revision != revision || p.version != self.selection_version {
                "画布或选区已变化，请重新读取后预览"
            } else {
                return true;
            };
            let mut stale = reject("STALE_PREVIEW", message);
            stale["requestId"] = p.request["requestId"].clone();
            if !expired {
                // Retain the superseded proposal in the local review list.
                stale["currentRevision"] = revision.into();
            }
            receipt.result = stale;
            !expired
        });
    }

    /// A timer needs to wake the WebView only when something actually expired.
    pub fn expire_access(&mut self) -> bool {
        let old = (self.sessions.len(), self.proposals.len());
        self.expire(false);
        old != (self.sessions.len(), self.proposals.len())
    }

    fn access_summary(&self) -> Vec<Value> {
        if self.sessions.is_empty() {
            return Vec::new();
        }
        // Keep history IDs in the session to filter changes and handle redo,
        // but report only artwork that still exists on the current board.
        let live: HashSet<_> = all(&self.doc).map(id).collect();
        self.sessions
            .iter()
            .map(|(client, s)| {
                let ids: Vec<_> = s
                    .ids
                    .iter()
                    .filter(|key| live.contains(key.as_str()))
                    .collect();
                json!({"client":client,"mode":s.mode,"ids":ids,"until":s.until,
                "valid":s.version == self.selection_version})
            })
            .collect()
    }

    /// No artwork, history, catalog or proposed documents on selection-only updates.
    pub fn selection_delta(&mut self) -> Value {
        self.expire(false);
        let statuses: Vec<_> = self
            .proposals
            .iter()
            .map(|p| {
                json!({"client":p.client, "requestId":p.request_id(), "revision":p.revision,
            "valid":p.version==self.selection_version && p.revision==self.revision()})
            })
            .collect();
        json!({"documentId":self.doc["documentId"],"revision":self.revision(),
            "activePage":self.active_page_id(),"selected":self.selected,
            "selectionVersion":self.selection_version,"access":self.access_summary(),
            "pending":self.pending,"enabled":self.enabled,"statuses":statuses})
    }

    pub(super) fn state(&mut self) -> Value {
        self.expire(false);
        let access = self.access_summary();
        let proposals: Vec<_> = self.proposals.iter().map(|p| {
            let valid = p.version == self.selection_version && p.revision == self.revision();
            let doc = &p.plan.doc;
            let preview = valid.then_some(doc);
            json!({"client":p.client,"requestId":p.request_id(),"expires":p.expires,"revision":p.revision,
                "diff":p.plan.diff,"summary":p.summary,"ops":p.request["ops"],"valid":valid,"preview":preview})
        }).collect();
        json!({"doc":self.doc,"pages":self.summaries(),"activePage":self.active_page_id(),"catalog":self.catalog,"selected":self.selected,
            "selectionVersion":self.selection_version,"undo":!self.history.is_empty(),"redo":!self.future.is_empty(),
            "events":self.events,"enabled":self.enabled,"pending":self.pending,"access":access,"proposals":proposals})
    }

    // Validate every requested ID *before* slicing. Scope is always the whole
    // selection. Paginate only the details, with a bounded payload for MCP.
    fn visible(&self, session: &Session, args: &Value, out: &mut Value, field: &str) -> Reply<()> {
        let grant: HashSet<_> = session.ids.iter().map(String::as_str).collect();
        let ids = if let Some(ids) = args.get("ids") {
            let ids: HashSet<_> = array(ids).iter().map(text).collect();
            if !ids.is_subset(&grant) {
                return Err(denied("访问超出授权"));
            }
            ids
        } else {
            grant
        };
        let offset = number(&args["offset"]).unwrap_or(0) as usize;
        let limit = number(&args["limit"]).unwrap_or(1000) as usize;
        let objects: Vec<_> = all(&self.doc).filter(|o| ids.contains(id(o))).collect();
        let total = objects.len();
        let mut output = Vec::new();
        let mut bytes = 0usize;
        for n in objects.into_iter().skip(offset).take(limit) {
            let item = if n.get("from").is_some() {
                json!({"id":n["id"],"points":n["points"],"locked":n["locked"],"routing":n["routing"]})
            } else {
                let editable = n.get("snapshot").is_none()
                    || array(&self.catalog).iter().any(|item| {
                        item["type"] == n["type"] && item["digest"] == n["snapshot"]["digest"]
                    });
                let ports = scidraw_geometry::ports(n)?;
                json!({"id":n["id"],"type":n["type"],"name":n["name"],"frameMm":n["frameMm"],
                  "params":n["params"],"locks":n["locks"],"ports":ports,"editable":editable})
            };
            bytes += item.to_string().len() + 1;
            if bytes > 1024 * 1024 && !output.is_empty() {
                break;
            }
            if bytes > 4 * 1024 * 1024 {
                return Err(invalid("对象详情过大，请使用本地编辑器检查"));
            }
            output.push(item);
        }
        let next = offset.saturating_add(output.len());
        out["offset"] = json!(offset);
        out["total"] = json!(total);
        out["truncated"] = json!(next < total);
        out["nextOffset"] = json!((next < total).then_some(next));
        out[field] = Value::Array(output);
        Ok(())
    }

    pub(super) fn preflight(&self, doc: &Value, ids: &[String]) -> Reply {
        let mut scene = scidraw_geometry::scene(doc)?;
        scene["boardId"] = doc["boards"][0]["id"].clone();
        project::restrict_parts(&mut scene, ids.iter().map(String::as_str));
        let issues = self.issues(&scene)?;
        let (errors, warnings): (Vec<_>, Vec<_>) = array(&issues)
            .iter()
            .partition(|i| i["severity"] == "error");
        Ok(json!({"errors":errors,"warnings":warnings}))
    }

    pub fn awaiting_pairing(&self, client: &str) -> bool {
        self.pending.iter().any(|id| id == client)
    }

    pub(super) fn require_pairing(&mut self, client: &str) -> Reply<()> {
        if client.is_empty() || !self.enabled {
            return Err(denied("请在工作台启用外部连接"));
        }
        if !self.sessions.contains_key(client) {
            if self.pending.len() < 8 && !self.pending.iter().any(|k| k == client) {
                self.pending.push(client.to_owned());
            }
            return Err(reject(
                "PAIRING_REQUIRED",
                "请在工作台的外部 Agent 面板允许此次连接",
            ));
        }
        Ok(())
    }

    pub(super) fn remote(&mut self, client: &str, tool: &str, a: &Value) -> Reply {
        self.expire(false);
        if client.is_empty() || !a.is_object() {
            return Err(invalid("连接信息或参数无效"));
        }
        let grant = self.sessions.get(client);
        if tool == "doctor" {
            keys(a, "")?;
            let authorized = grant.is_some_and(|s| s.version == self.selection_version);
            return Ok(
                json!({"status":"ok","apiVersion":1,"available":self.enabled,"authorized":authorized}),
            );
        }
        if !self.enabled {
            return Err(denied("请在工作台启用外部连接"));
        }
        self.require_pairing(client)?;
        let s = &self.sessions[client];
        if a.get("documentId")
            .is_some_and(|doc| *doc != self.doc["documentId"])
        {
            return Err(denied("无权读取其他文档"));
        }
        if tool == "change" {
            return self.change(client, a);
        }
        if tool == "undo" {
            keys(a, "documentId baseRevision selectionVersion transactionId")?;
            if number(&a["selectionVersion"]).is_none() || text(&a["transactionId"]).is_empty() {
                return Err(invalid("请提供事务编号和选区版本"));
            }
            self.check_revision(s, a)?;
            if a["documentId"] != self.doc["documentId"]
                || s.mode != "apply"
                || !self.history.back().is_some_and(|entry| {
                    entry.owner == Some(s.serial)
                        && entry.entry["transactionId"] == a["transactionId"]
                        && entry.entry["revision"] == self.doc["revision"]
                })
            {
                return Err(denied("只允许撤销本次授权最近提交且之后未被编辑的事务"));
            }
            let entry = self.revert(false, client)?;
            let grant = self
                .sessions
                .get_mut(client)
                .expect("grant held through undo");
            grant.until = self.services.now_ms() + GRANT_MS;
            let mut result = grant.filtered(&entry);
            result["status"] = "committed".into();
            result["committed"] = true.into();
            return Ok(result);
        }
        if s.version != self.selection_version {
            return Err(reject("SELECTION_CHANGED", "选区已变化，请重新配对"));
        }
        let fields = match tool {
            "context" => "documentId revision offset limit",
            "catalog" => "documentId revision query",
            "read" => "documentId revision ids offset limit",
            "changes" => "documentId revision since",
            "result" => "documentId revision requestId",
            "check" => "documentId revision profile",
            "cancel" => "documentId requestId",
            _ => return Err(reject("INVALID_TOOL", "未开放此工具")),
        };
        keys(a, fields)?;
        if a.get("revision").is_some_and(|v| number(v).is_none())
            || a.get("query").is_some_and(|v| !v.is_string())
            || a.get("profile").is_some_and(|v| text(v).is_empty())
            || a.get("ids").is_some_and(|v| !strings(v, 1000))
            || a.get("offset")
                .is_some_and(|v| number(v).is_none_or(|x| x > 4000))
            || a.get("limit")
                .is_some_and(|v| number(v).is_none_or(|x| !(1..=1000).contains(&x)))
        {
            return Err(invalid("读取参数无效"));
        }
        let request_id = text(&a["requestId"]);
        if matches!(tool, "result" | "cancel") && request_id.is_empty() {
            return Err(invalid("请提供请求编号"));
        }
        if a.get("revision")
            .is_some_and(|v| *v != self.doc["revision"])
        {
            return Err(reject("REVISION_CONFLICT", "修订已变化"));
        }
        let mut result = json!({"status":"ok","documentId":self.doc["documentId"],
            "revision":self.revision(),"selectionVersion":self.selection_version});
        match tool {
            "context" => {
                let ids = |name: &str| {
                    array(&self.doc[name])
                        .iter()
                        .map(id)
                        .filter(|x| s.includes(x))
                        .collect::<Vec<_>>()
                };
                result["apiVersion"] = 1.into();
                result["board"] = self.doc["boards"][0].clone();
                self.visible(s, a, &mut result, "selection")?;
                result["scope"] = json!({"boardId":self.doc["boards"][0]["id"],
                    "nodeIds":ids("nodes"),"edgeIds":ids("edges"),"selectionVersion":self.selection_version,
                    "edgePolicy":"incident-routes","allowCreate":s.can_add(&self.doc)});
                if s.mode == "redraw" {
                    result["scope"]["allowDelete"] = true.into();
                }
                result["permission"] = s.mode.clone().into();
                result["expiresAt"] = s.until.into();
            }
            "read" => self.visible(s, a, &mut result, "objects")?,
            "catalog" => {
                result["items"] = project::query(&self.catalog, text(&a["query"]));
            }
            "changes" => {
                let since = number(&a["since"]).ok_or_else(|| invalid("请提供起始修订号"))?;
                if since > self.revision() || self.revision() - since > self.events.len() as u64 {
                    return Err(reject("RESYNC_REQUIRED", "请重新获取上下文"));
                }
                result["changes"] = Value::Array(
                    self.events
                        .iter()
                        .filter(|e| e["revision"].as_u64() > Some(since))
                        .map(|e| s.filtered(e))
                        .collect(),
                );
            }
            "result" => {
                return s
                    .receipt(request_id)
                    .map(|r| r.result.clone())
                    .ok_or_else(|| reject("NOT_FOUND", "未找到请求"))
            }
            "check" => result["checks"] = self.preflight(&self.doc, &s.ids)?,
            "cancel" => return self.decide(client, request_id, &Value::Bool(false)),
            _ => unreachable!("validated read tool"),
        }
        Ok(result)
    }
}

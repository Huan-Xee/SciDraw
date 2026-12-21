//! All agent writes are checked twice: references before planning, then actual
//! object changes and rerouted edges before allowing a preview or a commit.
use super::*;
use access::{Receipt, GRANT_MS, PREVIEW_MS};

fn values(doc: &Value, ids: &[String]) -> Value {
    let mut out = json!({});
    for node in array(&doc["nodes"]) {
        let params = &node["params"];
        if let (Some(count), Some(highlight)) =
            (number(&params["count"]), number(&params["highlight"]))
        {
            if ids.iter().any(|k| k == id(node)) {
                let mut value = params.clone();
                value["normal"] = count.saturating_sub(highlight).into();
                out[id(node)] = value;
            }
        }
    }
    out
}

impl<S: Services> Engine<S> {
    pub(super) fn check_revision(&self, s: &Session, a: &Value) -> Reply<()> {
        let base = number(&a["baseRevision"]).ok_or_else(|| invalid("修订号无效"))?;
        if self.revision() != base {
            let mut changed = Vec::new();
            let mut seen = HashSet::new();
            if s.version == self.selection_version {
                for event in self
                    .events
                    .iter()
                    .filter(|e| number(&e["revision"]) > Some(base))
                {
                    for field in ["created", "updated", "deleted", "rerouted"] {
                        for key in array(&event["diff"][field]).iter().map(text) {
                            if s.includes(key) && seen.insert(key) {
                                changed.push(key);
                            }
                        }
                    }
                }
            }
            let mut conflict = reject("REVISION_CONFLICT", "画布已经修改，请重新读取");
            conflict["currentRevision"] = self.revision().into();
            conflict["baseRevision"] = base.into();
            conflict["changedIds"] = json!(changed);
            conflict["nextTool"] = "scidraw_changes".into();
            return Err(conflict);
        }
        let scope = a.get("scope").unwrap_or(a);
        let blank =
            s.allow_create && scope["allowCreate"] == true && all(&self.doc).next().is_none();
        let supplied = scope.get("selectionVersion");
        if s.version != self.selection_version
            || !(supplied.and_then(number) == Some(self.selection_version)
                || (blank && supplied.is_none()))
        {
            return Err(reject("SELECTION_CHANGED", "选区已变化，请重新授权"));
        }
        if self.busy {
            return Err(reject("OBJECT_BUSY", "正在手动调整对象"));
        }
        Ok(())
    }

    fn check_scope(&self, s: &Session, scope: &Value, ops: &[Value]) -> Reply<Vec<String>> {
        keys(
            scope,
            "boardId nodeIds edgeIds selectionVersion edgePolicy allowCreate allowDelete",
        )?;
        if !strings(&scope["nodeIds"], 1000)
            || scope.get("edgeIds").is_some_and(|v| !strings(v, 3000))
            || !matches!(
                text(&scope["edgePolicy"]),
                "incident-routes" | "created-only"
            )
        {
            return Err(invalid("操作范围无效"));
        }
        let nodes = array(&scope["nodeIds"]);
        let edges = array(&scope["edgeIds"]);
        if scope
            .get("allowDelete")
            .is_some_and(|v| !v.is_boolean() || (v == true && s.mode != "redraw"))
            || scope.get("allowCreate").is_some_and(|v| !v.is_boolean())
            || (number(&scope["selectionVersion"]).is_none()
                && (scope.get("selectionVersion").is_some()
                    || !nodes.is_empty()
                    || !edges.is_empty()))
        {
            return Err(invalid("授权参数无效"));
        }
        if scope["boardId"] != self.doc["boards"][0]["id"] {
            return Err(denied("画板未获授权"));
        }
        for (ids, kind) in [(nodes, "nodes"), (edges, "edges")] {
            let existing: HashSet<_> = array(&self.doc[kind]).iter().map(id).collect();
            if !ids
                .iter()
                .map(text)
                .all(|k| s.includes(k) && existing.contains(k))
            {
                return Err(denied("只能操作授权对象"));
            }
        }
        let creating = s.can_add(&self.doc) && scope["allowCreate"] == true;
        let redraw = s.mode == "redraw";
        let mut allowed = Vec::new();
        let mut ids = HashSet::new();
        for key in nodes.iter().chain(edges).map(text) {
            if ids.insert(key) {
                allowed.push(key.to_owned());
            }
        }
        let permitted = |v: &Value| ids.contains(text(v)) || (creating && text(v).starts_with('$'));
        for (index, op) in ops.iter().enumerate() {
            let kind = text(&op["op"]);
            if kind.is_empty() {
                return Err(invalid("操作格式无效"));
            }
            if op["type"] == "core.photo"
                || op.get("photoData").is_some()
                || (matches!(kind, "node.setParams" | "node.setText")
                    && array(&self.doc["nodes"])
                        .iter()
                        .any(|n| n["type"] == "core.photo" && n["id"] == op["id"]))
            {
                return Err(denied("请在本机照片面板中设置图片和标定"));
            }
            if matches!(kind, "node.create" | "edge.connect") && !creating {
                return Err(denied("在已有图稿中新增图形需要单独授权局部重绘"));
            }
            if kind == "edge.setWaypoints"
                && scope["edgePolicy"] == "created-only"
                && !text(&op["id"]).starts_with('$')
            {
                return Err(denied("不可修改已有连线"));
            }
            let in_scope = match kind {
                "node.create" => true,
                "object.delete" if redraw && scope["allowDelete"] == true => {
                    keys(op, "op id")?;
                    ids.contains(text(&op["id"]))
                }
                "node.resize" | "style.patch" if redraw => {
                    keys(op, "op id patch")?;
                    if !op["patch"].as_object().is_some_and(|p| !p.is_empty()) {
                        return Err(invalid("请输入修改项"));
                    }
                    if kind == "style.patch"
                        && scidraw_geometry::effects::FIELDS
                            .iter()
                            .any(|k| op["patch"].get(k).is_some())
                    {
                        return Err(denied("该操作需要在编辑器中执行"));
                    }
                    permitted(&op["id"])
                }
                "edge.connect" => permitted(&op["from"][0]) && permitted(&op["to"][0]),
                "layout.reflow" => {
                    op["targetIds"].is_array() && array(&op["targetIds"]).iter().all(permitted)
                }
                "node.setParams" | "node.setText" | "node.move" | "edge.setWaypoints" => {
                    permitted(&op["id"])
                }
                _ => {
                    let mut error = denied("该操作需要在编辑器中执行");
                    error["opIndex"] = index.into();
                    return Err(error);
                }
            };
            if !in_scope {
                return Err(denied("操作超出选区"));
            }
        }
        Ok(allowed)
    }

    fn check_delta(&self, scope: &Value, allowed: &[String], plan: &Plan) -> Reply<()> {
        let keys: HashSet<_> = allowed.iter().map(String::as_str).collect();
        let diff = &plan.diff;
        let permitted = |v: &Value| keys.contains(text(v));
        let existing: HashMap<_, _> = array(&self.doc["edges"])
            .iter()
            .map(|e| (id(e), e))
            .collect();
        let route = |v: &Value| {
            scope["edgePolicy"] == "incident-routes"
                && existing.get(text(v)).is_some_and(|e| {
                    permitted(v) || permitted(&e["from"][0]) || permitted(&e["to"][0])
                })
        };
        if !array(&diff["updated"]).iter().all(permitted)
            || !array(&diff["deleted"])
                .iter()
                .all(|v| scope["allowDelete"] == true && permitted(v))
            || !array(&diff["created"])
                .iter()
                .all(|v| plan.created.iter().any(|k| k == text(v)))
            || !array(&diff["rerouted"]).iter().all(route)
        {
            return Err(denied("修改超过授权范围"));
        }
        if !array(&diff["deleted"]).is_empty() {
            // Deleting a node also removes incident edges and can dissolve a
            // group. Check the resulting graph, including implicit effects.
            let removed: HashSet<_> = array(&diff["deleted"]).iter().map(text).collect();
            let deleted_nodes: Vec<_> = array(&self.doc["nodes"])
                .iter()
                .filter(|n| removed.contains(id(n)))
                .collect();
            if deleted_nodes.iter().any(|n| n["locks"]["style"] == true) {
                return Err(reject("OBJECT_LOCKED", "请先解锁对象样式"));
            }
            if !deleted_nodes.is_empty() && self.doc["groups"] != plan.doc["groups"] {
                let members = json!(deleted_nodes.iter().map(|n| id(n)).collect::<Vec<_>>());
                if groups::selection(&self.doc, &members)?
                    .iter()
                    .flat_map(|unit| &unit.nodes)
                    .any(|idx| !permitted(&self.doc["nodes"][*idx]["id"]))
                {
                    return Err(denied("移除编组成员需要选中整个组"));
                }
            }
        }
        if ["created", "updated", "rerouted", "deleted"]
            .iter()
            .all(|k| array(&diff[*k]).is_empty())
        {
            return Err(reject("NO_CHANGE", "内容没有变化"));
        }
        Ok(())
    }

    pub(super) fn change(&mut self, client: &str, a: &Value) -> Reply {
        let s = &self.sessions[client];
        if s.mode == "read" {
            return Err(denied("只有读取权限"));
        }
        let request_id = text(&a["requestId"]);
        if request_id.is_empty()
            || request_id.encode_utf16().count() > 200
            || request_id.chars().any(|ch| ch < ' ')
        {
            return Err(invalid("请求编号无效"));
        }
        if let Some(old) = s.receipt(request_id) {
            if s.version != self.selection_version {
                return Err(reject("SELECTION_CHANGED", "选区已变更"));
            }
            // Value equality treats object keys as unordered but preserves array order.
            if old.request != *a {
                return Err(reject("REQUEST_ID_REUSED", "请求编号已被其他内容使用"));
            }
            return Ok(old.result.clone());
        }
        let result = self.prepare(client, a).unwrap_or_else(|mut error| {
            error["requestId"] = request_id.into();
            error["documentId"] = self.doc["documentId"].clone();
            if let Some(k) = error.get("objectId") {
                if !self.sessions[client].includes(text(k)) {
                    if let Some(map) = error.as_object_mut() {
                        map.remove("objectId");
                    }
                    error["message"] = "修改影响授权范围外的图元，请调整位置或缩小修改范围".into();
                }
            }
            error
        });
        self.remember(client, a.clone(), result.clone());
        Ok(result)
    }

    pub(super) fn remember(&mut self, client: &str, request: Value, result: Value) {
        let grant = self.sessions.get_mut(client).expect("live grant");
        grant.requests.push_back(Receipt { request, result });
        // A pending proposal must keep its receipt even after 500 newer requests.
        let keep_recent = grant.requests.len().saturating_sub(500);
        for i in (0..keep_recent).rev() {
            let k = text(&grant.requests[i].request["requestId"]);
            if !self
                .proposals
                .iter()
                .any(|p| p.serial == grant.serial && p.request_id() == k)
            {
                grant.requests.remove(i);
            }
        }
    }

    fn prepare(&mut self, client: &str, a: &Value) -> Reply {
        let s = &self.sessions[client];
        keys(
            a,
            "apiVersion requestId documentId baseRevision mode scope ops checks",
        )?;
        if a["apiVersion"] != 1
            || !matches!(text(&a["mode"]), "preview" | "apply")
            || a["documentId"] != self.doc["documentId"]
        {
            return Err(denied("版本或文档不匹配"));
        }
        if let Some(checks) = a.get("checks") {
            if !strings(checks, 1000)
                || !array(checks)
                    .iter()
                    .all(|v| matches!(text(v), "geometry" | "bounds" | "ports" | "fonts"))
            {
                return Err(invalid("检查项无效"));
            }
        }
        let ops = array(&a["ops"]);
        if !(1..=200).contains(&ops.len()) {
            return Err(invalid("每批允许 1–200 项操作"));
        }
        self.check_revision(s, a)?;
        let mut relevant = self.check_scope(s, &a["scope"], ops)?;
        let mut plan = self.build(&a["ops"])?;
        self.check_delta(&a["scope"], &relevant, &plan)?;
        relevant.extend(plan.created.iter().cloned());
        plan.checks = self.preflight(&plan.doc, &relevant)?;
        if !array(&plan.checks["errors"]).is_empty() {
            return Err(reject("CHECK_FAILED", "图形预检未通过"));
        }
        if s.mode != "apply" || a["mode"] == "preview" {
            if self.proposals.len() >= 10 {
                return Err(invalid("请先处理已有的预览"));
            }
            let summary = values(&plan.doc, &relevant);
            let result = json!({"status":"pending","requestId":a["requestId"],"values":summary,
                "checks":plan.checks,"idMap":plan.id_map,"committed":false});
            self.proposals.push(Proposal {
                client: client.to_owned(),
                serial: s.serial,
                expires: self.services.now_ms() + PREVIEW_MS,
                revision: self.revision(),
                version: self.selection_version,
                request: a.clone(),
                summary,
                plan,
            });
            return Ok(result);
        }
        self.finish(client, a, &plan)
    }

    fn finish(&mut self, client: &str, a: &Value, plan: &Plan) -> Reply {
        let s = &self.sessions[client];
        if self.services.now_ms() >= s.until {
            return Err(reject("SESSION_EXPIRED", "会话已过期"));
        }
        self.check_revision(s, a)?;
        let label = format!("外部修改 · {} 项", array(&a["ops"]).len());
        let entry = self.commit(
            plan.doc.clone(),
            plan.diff.clone(),
            client,
            &label,
            Action::Edit(Some(s.serial)),
        )?;
        let grant = self
            .sessions
            .get_mut(client)
            .expect("grant held through commit");
        grant.ids.extend(plan.created.iter().cloned());
        grant.until = self.services.now_ms() + GRANT_MS;
        let mut result = grant.filtered(&entry);
        if grant.mode == "redraw" && !array(&entry["diff"]["deleted"]).is_empty() {
            // Only the user's acceptance can narrow this grant. Keep its
            // receipt accessible, without retaining IDs of deleted objects.
            let live: HashSet<_> = all(&self.doc).map(id).collect();
            grant.ids.retain(|key| live.contains(key.as_str()));
            grant.version = self.selection_version;
        }
        result["status"] = "committed".into();
        result["requestId"] = a["requestId"].clone();
        result["documentId"] = self.doc["documentId"].clone();
        result["idMap"] = plan.id_map.clone();
        result["values"] = values(&self.doc, &grant.ids);
        result["checks"] = plan.checks.clone();
        result["undoable"] = true.into();
        result["committed"] = true.into();
        Ok(result)
    }

    pub(super) fn decide(&mut self, client: &str, request_id: &str, accept: &Value) -> Reply {
        self.expire(false);
        let index = self
            .proposals
            .iter()
            .position(|p| p.client == client && p.request_id() == request_id)
            .ok_or_else(|| reject("NOT_FOUND", "预览已失效"))?;
        let accept = accept
            .as_bool()
            .ok_or_else(|| invalid("请确认或拒绝预览"))?;
        let p = self.proposals.remove(index);
        let result = if accept {
            match self.finish(client, &p.request, &p.plan) {
                Ok(result) => result,
                Err(e) => {
                    // Preserve a failed approval for cancellation or a disk retry.
                    self.proposals.insert(index, p);
                    return Err(e);
                }
            }
        } else {
            json!({"status":"cancelled","requestId":request_id,"committed":false})
        };
        let receipt = self
            .sessions
            .get_mut(client)
            .and_then(|s| s.receipt_mut(request_id))
            .expect("expire verified the exact pairing and pinned receipt");
        receipt.result = result.clone();
        Ok(result)
    }
}

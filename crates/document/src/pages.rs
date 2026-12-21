//! The active page uses the v1 editor shape. An optional manifest stores the
//! order and names, plus the content of inactive pages. Only explicit saves
//! and recovery checkpoints need the complete document.
use super::*;
use scidraw_geometry as g;

const CONTENT: &[&str] = &["boards", "nodes", "edges", "order", "groups", "guides"];
const FIRST: &str = "画板 01";

fn page_id(doc: &Value) -> &str {
    id(&doc["boards"][0])
}
fn valid_name(v: &Value) -> bool {
    g::string(v, 200) && !text(v).trim().is_empty()
}

fn suggested_name(pages: &[Value], source: Option<&str>, labels: DefaultLabels) -> String {
    let names: HashSet<_> = pages.iter().map(|p| text(&p["name"])).collect();
    let mut index = if source.is_some() { 1 } else { pages.len() + 1 };
    loop {
        let name = match source {
            None => format!("{} {index:02}", labels.get("画板")),
            Some(label) => {
                let suffix = if index == 1 {
                    format!(" {}", labels.get("副本"))
                } else {
                    format!(" {} {index}", labels.get("副本"))
                };
                let mut name = label.to_owned();
                while name.encode_utf16().count() + suffix.encode_utf16().count() > 200 {
                    name.pop();
                }
                name + &suffix
            }
        };
        if !names.contains(name.as_str()) {
            return name;
        }
        index += 1;
    }
}

fn content(mut doc: Value) -> Value {
    doc.as_object_mut()
        .unwrap()
        .retain(|k, _| CONTENT.contains(&k.as_str()));
    doc
}

fn page_doc(project: &Value, mut data: Value) -> Value {
    for key in ["format", "schemaVersion", "documentId", "revision", "title"] {
        data[key] = project[key].clone();
    }
    data
}

/// Make the legacy single-board representation byte-for-byte stable.
fn standalone(pages: &[Value]) -> bool {
    pages.len() == 1 && pages[0]["name"] == FIRST
}
pub(super) fn assemble(doc: &Value, pages: &[Value]) -> Value {
    let mut out = doc.clone();
    if !standalone(pages) {
        out["pages"] = Value::Array(pages.to_vec());
    }
    out
}

/// The writer is exclusive during the checkpoint. Move inactive pages into
/// the document only for this call, and restore them on both success and
/// failure. Moving one node must not clone every snapshot on every page.
pub(super) fn checkpoint(
    services: &impl Services,
    previous: Option<&Value>,
    doc: &mut Value,
    pages: &mut Vec<Value>,
) -> Result<(), String> {
    if standalone(pages) {
        return services.try_journal(previous, doc);
    }
    doc["pages"] = Value::Array(std::mem::take(pages));
    let saved = services.try_journal(previous, doc);
    let Some(Value::Array(restored)) = doc.as_object_mut().unwrap().remove("pages") else {
        unreachable!("journal receives an immutable document")
    };
    *pages = restored;
    saved
}

// Canonical form used for structural edits. Since the active page is now a
// regular row, only added/removed pages or changed names enter undo history.
fn focus(project: &Value, mut book: Value, key: &str) -> Reply<(Value, Vec<Value>)> {
    let items = book
        .as_array_mut()
        .ok_or_else(|| invalid("无效的画板列表"))?;
    let row = items
        .iter_mut()
        .find(|p| id(p) == key)
        .ok_or_else(|| invalid("找不到画板"))?;
    let active = row
        .as_object_mut()
        .and_then(|r| r.remove("content"))
        .ok_or_else(|| invalid("画板数据缺失"))?;
    let doc = page_doc(project, active);
    Ok((doc, std::mem::take(items)))
}

// Switching the active projection never creates or deletes objects. Only
// additions/removals in the canonical page list contribute to the event.
fn structural_diff(before: &Value, after: &Value) -> Value {
    fn absent_from(book: &Value, other: &Value) -> Vec<Value> {
        let keys: HashSet<_> = array(other).iter().map(id).collect();
        array(book)
            .iter()
            .filter(|p| !keys.contains(id(p)))
            .flat_map(|p| all(&p["content"]))
            .map(|obj| obj["id"].clone())
            .collect()
    }
    json!({"created":absent_from(after,before), "updated":[],
        "deleted":absent_from(before,after),"rerouted":[]})
}

pub(super) fn copied_page(mut data: Value, new_id: &str) -> Value {
    let remap: HashMap<String, String> = ["nodes", "edges", "groups"]
        .iter()
        .flat_map(|k| array(&data[*k]))
        .map(|v| (id(v).to_owned(), project::uid()))
        .collect();
    let rewrite = |v: &mut Value| {
        if let Some(key) = remap.get(text(v)) {
            *v = key.clone().into()
        }
    };
    data["boards"][0]["id"] = new_id.into();
    for n in data["nodes"].as_array_mut().unwrap() {
        rewrite(&mut n["id"]);
        n["boardId"] = new_id.into();
        if n.get("snapshotRef").is_some() {
            n["snapshotRef"] = format!("snapshots/{}.json", id(n)).into();
        }
    }
    for key in data["order"].as_array_mut().unwrap() {
        rewrite(key);
    }
    for e in data["edges"].as_array_mut().unwrap() {
        rewrite(&mut e["id"]);
        for key in ["from", "to"] {
            rewrite(&mut e[key][0]);
        }
    }
    if let Some(groups) = data.get_mut("groups").and_then(Value::as_array_mut) {
        for group in groups {
            rewrite(&mut group["id"]);
            for key in group["members"].as_array_mut().unwrap() {
                rewrite(key);
            }
        }
    }
    data
}

impl<S: Services> Engine<S> {
    pub fn active_page_id(&self) -> &str {
        page_id(&self.doc)
    }

    pub(super) fn summaries(&self) -> Vec<Value> {
        self.pages.iter().map(|p|{
            let page=p.get("content").unwrap_or(&self.doc);
            let b=&page["boards"][0];
            json!({"id":p["id"],"name":p["name"],"widthMm":b["widthMm"],"heightMm":b["heightMm"]})
        }).collect()
    }

    pub(super) fn parse_pages(&self, doc: &mut Value, catalog: &Value) -> Reply<Vec<Value>> {
        let raw = doc.as_object_mut().and_then(|o| o.remove("pages"));
        self.validate_loaded(doc, catalog)?;
        let key = page_id(doc);
        let mut pages = match raw {
            Some(Value::Array(rows)) if !rows.is_empty() => rows,
            None => return Ok(vec![json!({"id":key,"name":FIRST})]),
            _ => return Err(invalid("工程画板列表无效")),
        };
        let mut identities = HashSet::new();
        let mut objects = HashSet::new();
        for p in &mut pages {
            keys(p, "id name content")?;
            if !g::id(&p["id"]) || !identities.insert(id(p).to_owned()) || !valid_name(&p["name"]) {
                return Err(invalid("画板标识重复或名称无效"));
            }
            let page = if id(p) == key {
                if p.get("content").is_some() {
                    return Err(invalid("当前画板数据重复"));
                }
                &*doc
            } else {
                keys(&p["content"], "boards nodes edges order groups guides")?;
                let other = page_doc(doc, p["content"].take());
                if page_id(&other) != id(p) {
                    return Err(invalid("画板引用与内容不符"));
                }
                self.validate_loaded(&other, catalog)?;
                p["content"] = content(other);
                &p["content"]
            };
            if !all(page)
                .chain(array(&page["groups"]))
                .all(|v| objects.insert(id(v).to_owned()))
            {
                return Err(invalid("不同画板的对象标识不可重复"));
            }
        }
        if !identities.contains(key) {
            return Err(invalid("缺少当前画板"));
        }
        Ok(pages)
    }

    pub(super) fn reset_page_access(&mut self) {
        self.busy = false;
        self.selected.clear();
        self.selection_version += 1;
        self.disconnect();
    }

    fn book(&self) -> Value {
        let mut pages = self.pages.clone();
        let active = pages
            .iter_mut()
            .find(|v| id(v) == self.active_page_id())
            .unwrap();
        active["content"] = content(self.doc.clone());
        Value::Array(pages)
    }

    pub(super) fn page(&mut self, a: &Value) -> Reply<()> {
        if a["revision"] != self.doc["revision"] {
            return Err(reject("REVISION_CONFLICT", "图稿已更新，请重新操作"));
        }
        if self.busy {
            return Err(reject("OBJECT_BUSY", "请先结束当前拖动"));
        }
        let kind = text(&a["kind"]);
        let key = a.get("id").map(text).unwrap_or(self.active_page_id());
        let at = self
            .pages
            .iter()
            .position(|v| id(v) == key)
            .ok_or_else(|| invalid("找不到画板"))?;
        if kind == "switch" {
            if key == self.active_page_id() {
                return Ok(());
            }
            // Navigation has no revision, undo or checkpoint side effects.
            let from = self
                .pages
                .iter()
                .position(|v| id(v) == self.active_page_id())
                .unwrap();
            let next = self.pages[at]
                .as_object_mut()
                .unwrap()
                .remove("content")
                .unwrap();
            let active = page_doc(&self.doc, next);
            self.pages[from]["content"] = content(std::mem::replace(&mut self.doc, active));
            self.reset_page_access();
            return Ok(());
        }
        let mut book = self.book();
        let items = book.as_array_mut().unwrap();
        if standalone(items) && matches!(kind, "import" | "add" | "duplicate") {
            items[0]["name"] = self.labels.get(FIRST).into();
        }
        let mut target = self.active_page_id().to_owned();
        let label = match kind {
            "import" => {
                // Imported sheets are independent copies. Validate every one
                // before the history entry and recovery checkpoint are created.
                let incoming = array(&a["sheets"]);
                if !(1..=64).contains(&incoming.len()) {
                    return Err(invalid("一次导入应包含 1 至 64 张画板"));
                }
                for (i, page) in incoming.iter().enumerate() {
                    if !valid_name(&page["name"]) {
                        return Err(invalid("导入画板名称无效"));
                    }
                    let payload = &page["content"];
                    keys(payload, "boards nodes edges order groups guides")?;
                    let local = page_doc(&self.doc, payload.clone());
                    self.validate_loaded(&local, &self.catalog)?;
                    let new_id = project::uid();
                    if i == 0 {
                        target = new_id.clone();
                    }
                    let copy = copied_page(payload.clone(), &new_id);
                    self.validate_loaded(&page_doc(&self.doc, copy.clone()), &self.catalog)?;
                    items.insert(
                        at + 1 + i,
                        json!({"id":new_id,"name":page["name"],"content":copy}),
                    );
                }
                "导入画板"
            }
            "add" | "duplicate" => {
                target = project::uid();
                let source = &items[at];
                let (label, fallback, data) = if kind == "add" {
                    let b = &source["content"]["boards"][0];
                    (
                        "新增画板",
                        suggested_name(items, None, self.labels),
                        json!({
                            "boards":[{"id":target,"widthMm":a.get("widthMm").unwrap_or(&b["widthMm"]),"heightMm":a.get("heightMm").unwrap_or(&b["heightMm"]),"profile":b["profile"]}],
                            "nodes":[],"edges":[],"order":[]
                        }),
                    )
                } else {
                    (
                        "复制画板",
                        suggested_name(items, Some(text(&source["name"])), self.labels),
                        copied_page(source["content"].clone(), &target),
                    )
                };
                let name = a.get("name").map(text).unwrap_or(&fallback).trim();
                let mut page = json!({"id":target,"name":name});
                page["content"] = data;
                if !valid_name(&page["name"]) {
                    return Err(invalid("画板名称应为 1 至 200 个字符"));
                }
                items.insert(at + 1, page);
                label
            }
            "rename" => {
                if !valid_name(&a["name"]) {
                    return Err(invalid("画板名称应为 1 至 200 个字符"));
                }
                items[at]["name"] = text(&a["name"]).trim().into();
                "重命名画板"
            }
            "move" => {
                let to = number(&a["index"])
                    .filter(|n| (*n as usize) < items.len())
                    .ok_or_else(|| invalid("画板序号无效"))? as usize;
                let page = items.remove(at);
                items.insert(to, page);
                "调整画板顺序"
            }
            "remove" => {
                if items.len() == 1 {
                    return Err(invalid("请至少保留一个画板"));
                }
                items.remove(at);
                if target == key {
                    target = id(&items[at.min(items.len() - 1)]).to_owned();
                }
                "删除画板"
            }
            _ => return Err(invalid("未知画板操作")),
        };
        let next = self.structure(book, &target, self.active_page_id(), None)?;
        self.publish(next, "手动", label, Action::Edit(None))?;
        Ok(())
    }

    // Restore all pages as a single local transaction. Keep the current
    // document identity and the monotone revision clock, including on replay.
    pub(super) fn restore_version(&mut self, mut doc: Value) -> Reply<()> {
        if self.busy {
            return Err(reject("OBJECT_BUSY", "请先结束当前拖动"));
        }
        if doc["documentId"] != self.doc["documentId"] {
            return Err(invalid("版本不属于当前工程"));
        }
        let mut pages = self.parse_pages(&mut doc, &self.catalog)?;
        let target = page_id(&doc).to_owned();
        let title = text(&doc["title"]).to_owned();
        let row = pages
            .iter_mut()
            .find(|p| id(p) == target)
            .ok_or_else(|| invalid("找不到版本中的画板"))?;
        row["content"] = content(doc);
        let next = self.structure(
            Value::Array(pages),
            &target,
            self.active_page_id(),
            Some(&title),
        )?;
        self.publish(next, "手动", "恢复历史版本", Action::Edit(None))?;
        Ok(())
    }
    fn structure(
        &self,
        book: Value,
        target: &str,
        from: &str,
        restore_title: Option<&str>,
    ) -> Reply<Transition> {
        let before = self.book();
        if before == book && restore_title.is_none_or(|s| s == self.doc["title"]) {
            return Err(reject("NO_CHANGE", "内容没有变化"));
        }
        let inverse = Change::Pages {
            target: from.to_owned(),
            other: target.to_owned(),
            restore_title: restore_title.map(|_| text(&self.doc["title"]).to_owned()),
            patch: history::Patch::inverse(&before, &book),
        };
        let diff = structural_diff(&before, &book);
        let (mut doc, pages) = focus(&self.doc, book, target)?;
        if let Some(label) = restore_title {
            doc["title"] = label.into();
        }
        project::validate(&doc, &self.catalog)?;
        Ok(Transition {
            doc,
            pages: Some(pages),
            inverse,
            diff,
        })
    }

    pub(super) fn replay(&self, change: &Change) -> Reply<Transition> {
        match change {
            Change::Pages {
                target,
                other,
                restore_title,
                patch,
            } => {
                let mut book = self.book();
                patch.apply(&mut book)?;
                self.structure(book, target, other, restore_title.as_deref())
            }
            Change::Edit { page, patch } => {
                let (prior, pages);
                let before = if page == self.active_page_id() {
                    pages = None;
                    &self.doc
                } else {
                    let (active, others) = focus(&self.doc, self.book(), page)?;
                    prior = active;
                    pages = Some(others);
                    &prior
                };
                let mut doc = before.clone();
                patch.apply(&mut doc)?;
                project::validate(&doc, &self.catalog)?;
                let routes = project::rerouted(before, &doc, false)?;
                let diff = Self::diff_between(before, &doc, routes)?;
                Transition::edit(before, doc, pages, diff)
            }
        }
    }
}

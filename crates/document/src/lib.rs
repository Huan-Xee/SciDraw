//! Single writer for the GUI, CLI and MCP. The host serializes calls to this
//! engine. A candidate can only become the live document through `publish`.
mod access;
mod agent;
mod boolean;
mod brush;
mod change;
mod edit;
mod groups;
mod guides;
mod history;
mod layout;
mod pages;
pub mod panels;
mod project;
mod repeat;

use access::{Proposal, Session};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::time::{SystemTime, UNIX_EPOCH};

/// Validate a self-contained artboard without installing or executing any pack.
pub fn validate_artboard(mut doc: Value) -> Result<(), String> {
    normalize_numbers(&mut doc);
    scidraw_geometry::catalog(&json!([]))
        .and_then(|catalog| project::validate(&doc, &catalog))
        .map(|_| ())
        .map_err(|e| text(&e["message"]).to_owned())
}

pub trait Services {
    /// Durably replace the recovery snapshot. Failure leaves the engine unchanged.
    fn journal(&self, doc: &Value) -> bool;
    /// Preserve useful file errors for the UI. In-memory hosts only need journal().
    fn try_journal(&self, _previous: Option<&Value>, doc: &Value) -> Result<(), String> {
        self.journal(doc)
            .then_some(())
            .ok_or_else(|| "请检查工程容量和磁盘空间".into())
    }
    /// Return the native preflight issue array.
    fn check(&self, scene: &Value) -> Value;
    fn now_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }
}

type Reply<T = Value> = Result<T, Value>;
const MAX_INTEGER: u64 = (1 << 53) - 1;
const MAX_HISTORY: usize = 50;
const MAX_EVENTS: usize = 200;

fn reject(code: &str, message: &str) -> Value {
    json!({"status":"rejected","committed":false,"code":code,"message":message})
}
fn invalid(message: &str) -> Value {
    reject("INVALID_INPUT", message)
}
fn denied(message: &str) -> Value {
    reject("SCOPE_DENIED", message)
}
// JSON from other hosts may encode 12 and 12.0 interchangeably. Canonicalize
// integral coordinates to avoid phantom changes and preserve idempotency.
fn normalize_numbers(v: &mut Value) {
    match v {
        Value::Array(items) => items.iter_mut().for_each(normalize_numbers),
        Value::Object(fields) => fields.values_mut().for_each(normalize_numbers),
        Value::Number(n) if n.is_f64() => {
            if let Some(f) = n
                .as_f64()
                .filter(|f| f.fract() == 0.0 && f.abs() <= MAX_INTEGER as f64)
            {
                *n = (f as i64).into();
            }
        }
        _ => {}
    }
}

fn number(v: &Value) -> Option<u64> {
    v.as_u64().filter(|n| *n <= MAX_INTEGER)
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn array(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn strings(v: &Value, max: usize) -> bool {
    v.is_array() && array(v).len() <= max && array(v).iter().all(|s| !text(s).is_empty())
}
fn keys(v: &Value, fields: &str) -> Reply<()> {
    let map = v.as_object().ok_or_else(|| invalid("需要对象格式"))?;
    if let Some(k) = map
        .keys()
        .find(|k| !fields.split_whitespace().any(|key| key == *k))
    {
        return Err(invalid(&format!("未知字段 {k}")));
    }
    Ok(())
}
fn all(doc: &Value) -> impl Iterator<Item = &Value> {
    array(&doc["nodes"]).iter().chain(array(&doc["edges"]))
}
fn id(v: &Value) -> &str {
    text(&v["id"])
}

enum Change {
    Edit {
        page: String,
        patch: history::Patch,
    },
    Pages {
        target: String,
        other: String,
        restore_title: Option<String>,
        patch: history::Patch,
    },
}

struct Transition {
    doc: Value,
    pages: Option<Vec<Value>>,
    inverse: Change,
    diff: Value,
}

impl Transition {
    fn edit(before: &Value, mut doc: Value, pages: Option<Vec<Value>>, diff: Value) -> Reply<Self> {
        doc["revision"] = before["revision"].clone();
        if &doc == before {
            return Err(reject("NO_CHANGE", "内容没有变化"));
        }
        let inverse = Change::Edit {
            page: id(&before["boards"][0]).to_owned(),
            patch: history::Patch::inverse(before, &doc),
        };
        Ok(Self {
            doc,
            pages,
            inverse,
            diff,
        })
    }
}

struct HistoryEntry {
    entry: Value,
    owner: Option<u64>,
    change: Change,
}

enum Action {
    Edit(Option<u64>),
    Undo,
    Redo,
}

struct Plan {
    doc: Value,
    diff: Value,
    created: Vec<String>,
    id_map: Value,
    checks: Value,
}

// Desktop labels apply only when generating content. Existing drawings,
// explicit parameter values and plug-in definitions always win.
#[derive(Clone, Copy, Default)]
struct DefaultLabels {
    locale: &'static str,
    strings: Option<&'static HashMap<String, String>>,
}

impl DefaultLabels {
    fn get(self, key: &str) -> &str {
        self.strings
            .and_then(|map| map.get(key))
            .map_or(key, String::as_str)
    }

    // Captions are part of the exported drawing. Store their locale only on
    // newly generated strips so a UI language change never relabels a figure.
    fn strip(self, params: &mut Value) {
        if self.strings.is_some() && params.get("labelLocale").is_none() {
            params["labelLocale"] = self.locale.into();
        }
    }
}

pub struct Engine<S> {
    services: S,
    labels: DefaultLabels,
    doc: Value,
    pages: Vec<Value>,
    catalog: Value,
    selected: Vec<String>,
    selection_version: u64,
    busy: bool,
    repeat: Option<repeat::Edit>,
    history: VecDeque<HistoryEntry>,
    future: Vec<HistoryEntry>,
    events: VecDeque<Value>,
    enabled: bool,
    pending: Vec<String>,
    sessions: BTreeMap<String, Session>,
    next_grant: u64,
    proposals: Vec<Proposal>,
}

impl<S: Services> Engine<S> {
    pub fn new(services: S) -> Self {
        Self {
            services,
            labels: DefaultLabels::default(),
            doc: Value::Null,
            pages: Vec::new(),
            catalog: json!([]),
            selected: Vec::new(),
            selection_version: 0,
            busy: false,
            repeat: None,
            history: VecDeque::new(),
            future: Vec::new(),
            events: VecDeque::new(),
            enabled: false,
            pending: Vec::new(),
            sessions: BTreeMap::new(),
            next_grant: 0,
            proposals: Vec::new(),
        }
    }

    pub fn can_repeat(&self) -> bool {
        self.repeat.is_some()
    }

    pub fn set_default_labels(
        &mut self,
        locale: &'static str,
        strings: Option<&'static HashMap<String, String>>,
    ) {
        self.labels = DefaultLabels { locale, strings };
    }

    pub fn call(&mut self, mut input: Value) -> Value {
        normalize_numbers(&mut input);
        self.dispatch(input).unwrap_or_else(|e| e)
    }

    fn dispatch(&mut self, mut a: Value) -> Reply {
        let action = text(&a["action"]);
        if self.doc.is_null() && action != "init" {
            return Err(invalid("请先初始化文档服务"));
        }
        match action {
            "init" | "plugins" => {
                let init = action == "init";
                let packs = a.get("packs").cloned().unwrap_or_else(|| json!([]));
                let catalog = scidraw_geometry::catalog(&packs)?;
                if init {
                    let sample = !a["blank"].is_object();
                    let doc = if sample {
                        project::demo(&catalog, self.labels)?
                    } else {
                        project::new_document(&catalog, &a["blank"], self.labels)?
                    };
                    self.open(doc, &catalog, sample)?;
                } else {
                    self.invalidate_previews();
                }
                self.catalog = catalog;
            }
            "new" | "open" => {
                let doc = if action == "new" {
                    project::new_document(&self.catalog, &a, self.labels)?
                } else {
                    a["doc"].take()
                };
                let catalog = self.catalog.clone();
                self.open(doc, &catalog, false)?;
            }
            "state" => return Ok(self.state()),
            "doc" => return Ok(pages::assemble(&self.doc, &self.pages)),
            "page" => self.page(&a)?,
            "restoreVersion" => {
                if a["revision"] != self.doc["revision"] || a["pageId"] != self.active_page_id() {
                    return Err(reject(
                        "REVISION_CONFLICT",
                        "图稿已变化，请重新打开历史版本",
                    ));
                }
                self.restore_version(a["doc"].take())?;
            }
            "styleSample" => return brush::sample(&self.doc, text(&a["id"])),
            "draft" => return Ok(self.build(&a["ops"])?.doc),
            "scene" => return scidraw_geometry::scene(&self.doc),
            "select" => {
                let existing: HashSet<_> = all(&self.doc).map(id).collect();
                if !a["ids"].is_array()
                    || array(&a["ids"]).iter().any(|x| !existing.contains(text(x)))
                {
                    return Err(invalid("对象不存在"));
                }
                let mut seen = HashSet::new();
                self.select(
                    array(&a["ids"])
                        .iter()
                        .map(text)
                        .filter(|x| seen.insert(*x))
                        .map(str::to_owned)
                        .collect(),
                );
            }
            "busy" => self.busy = !text(&a["id"]).is_empty(),
            "edit" => {
                if a["revision"] != self.doc["revision"] {
                    return Err(reject("REVISION_CONFLICT", "图稿已更新，请重新操作"));
                }
                let replay = a["ops"][0]["op"] == "editor.repeat";
                let reloaded;
                let ops = if replay {
                    if array(&a["ops"]).len() != 1 {
                        return Err(invalid("重复操作不能与其他操作合并"));
                    }
                    keys(&a["ops"][0], "op")?;
                    reloaded = self
                        .repeat
                        .as_ref()
                        .ok_or_else(|| invalid("暂无可重复的操作"))?
                        .operations(&self.doc, &self.selected)?;
                    &reloaded
                } else {
                    &a["ops"]
                };
                let plan = self.build(ops)?;
                let repeat = if replay {
                    None
                } else {
                    repeat::Edit::capture(&self.doc, ops)
                };
                let label = a["label"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("编辑");
                self.commit(plan.doc, plan.diff, "手动", label, Action::Edit(None))?;
                if !replay {
                    self.repeat = repeat;
                }
                if !plan.created.is_empty() {
                    self.select(plan.created);
                }
            }
            "undo" | "redo" => {
                self.revert(action == "redo", "手动")?;
            }
            "bridge" => {
                self.enabled = a["enabled"] == true;
                self.disconnect();
            }
            "allow" => self.allow(text(&a["client"]), text(&a["mode"]))?,
            "deny" => self.revoke(text(&a["client"])),
            "decide" => {
                return self.decide(text(&a["client"]), text(&a["requestId"]), &a["accept"])
            }
            "remote" => return self.remote(text(&a["client"]), text(&a["tool"]), &a["args"]),
            _ => return Err(invalid("未知操作")),
        }
        Ok(json!({"status":"ok","revision":self.doc["revision"]}))
    }

    /// The active projection, without cloning the sheets and plugin snapshots.
    pub fn active_document(&self) -> &Value {
        &self.doc
    }
    /// Validate a local archive before previewing it, without navigating to it.
    pub fn checked_project(&self, mut doc: Value) -> Result<Value, String> {
        normalize_numbers(&mut doc);
        let pages = self
            .parse_pages(&mut doc, &self.catalog)
            .map_err(|e| text(&e["message"]).to_owned())?;
        Ok(pages::assemble(&doc, &pages))
    }
    pub fn revision(&self) -> u64 {
        number(&self.doc["revision"]).unwrap_or_default()
    }

    fn open(&mut self, mut doc: Value, catalog: &Value, select_strip: bool) -> Reply<()> {
        if number(&doc["revision"]).is_none() {
            return Err(invalid("工程格式不受支持"));
        }
        normalize_numbers(&mut doc);
        // Archives and recovery journals share this entry point. Migrate only
        // the v1 header, leaving user text and locked plug-in snapshots intact.
        if doc["format"] == "sfig" && doc["schemaVersion"] == 1 {
            doc["format"] = "scidraw".into();
        }
        let pages = self.parse_pages(&mut doc, catalog)?;
        self.replace_document(doc, pages, select_strip);
        Ok(())
    }

    fn replace_document(&mut self, doc: Value, pages: Vec<Value>, select_strip: bool) {
        self.pages = pages;
        self.doc = doc;
        self.selected.clear();
        if select_strip {
            if let Some(strip) = all(&self.doc).find(|n| n["type"] == "core.strip") {
                self.selected.push(id(strip).to_owned());
            }
        }
        self.selection_version += 1;
        self.busy = false;
        self.repeat = None;
        self.history.clear();
        self.future.clear();
        self.events.clear();
        self.disconnect();
    }

    fn validate_loaded(&self, doc: &Value, catalog: &Value) -> Reply<()> {
        let mut scene = project::validate(doc, catalog)?;
        let snapshot_ids = array(&doc["nodes"])
            .iter()
            .filter(|n| n.get("snapshot").is_some())
            .map(id);
        project::restrict_parts(&mut scene, snapshot_ids);
        let issues = self.issues(&scene)?;
        if let Some(issue) = array(&issues).iter().find(|v| v["severity"] == "error") {
            let mut e = invalid(issue["message"].as_str().unwrap_or("快照图元无效"));
            if let Some(object) = issue.get("objectId") {
                e["objectId"] = object.clone();
            }
            return Err(e);
        }
        Ok(())
    }

    fn issues(&self, scene: &Value) -> Reply {
        if array(&scene["parts"]).is_empty() {
            return Ok(json!([]));
        }
        let issues = self.services.check(scene);
        if !issues.is_array() {
            return Err(reject("CHECK_FAILED", "无法读取图形预检结果"));
        }
        Ok(issues)
    }

    fn select(&mut self, ids: Vec<String>) {
        if ids != self.selected {
            self.selected = ids;
            self.selection_version += 1;
        }
    }

    fn build(&self, ops: &Value) -> Reply<Plan> {
        if !(1..=200).contains(&array(ops).len()) {
            return Err(invalid("每批允许 1–200 项操作"));
        }
        let candidate = edit::build(&self.doc, &self.catalog, array(ops), self.labels)?;
        let diff = self.diff(&candidate.doc, candidate.rerouted)?;
        Ok(Plan {
            doc: candidate.doc,
            diff,
            created: candidate.created,
            id_map: json!(candidate.bindings),
            checks: Value::Null,
        })
    }

    fn diff(&self, doc: &Value, rerouted: Value) -> Reply {
        Self::diff_between(&self.doc, doc, rerouted)
    }

    fn diff_between(prior: &Value, doc: &Value, rerouted: Value) -> Reply {
        if doc["documentId"] != prior["documentId"] || !rerouted.is_array() {
            return Err(invalid("无效的候选图稿"));
        }
        let before: HashMap<_, _> = all(prior).map(|n| (id(n), n)).collect();
        let after: HashSet<_> = all(doc).map(id).collect();
        let mut created = Vec::new();
        let mut updated = Vec::new();
        for node in all(doc) {
            let key = id(node);
            match before.get(key) {
                None => created.push(key),
                Some(old) if *old != node => updated.push(key),
                Some(_) => (),
            }
        }
        let deleted: Vec<_> = all(prior).map(id).filter(|k| !after.contains(k)).collect();
        Ok(json!({"created":created,"updated":updated,"deleted":deleted,"rerouted":rerouted}))
    }

    fn commit(
        &mut self,
        doc: Value,
        diff: Value,
        author: &str,
        label: &str,
        action: Action,
    ) -> Reply {
        let transition = Transition::edit(&self.doc, doc, None, diff)?;
        self.publish(transition, author, label, action)
    }

    fn publish(&mut self, next: Transition, author: &str, label: &str, action: Action) -> Reply {
        let Transition {
            mut doc,
            mut pages,
            inverse,
            diff,
        } = next;
        let changed_page = doc["boards"][0]["id"] != self.doc["boards"][0]["id"];
        let reset = changed_page
            || matches!(
                &inverse,
                Change::Pages {
                    restore_title: Some(_),
                    ..
                }
            );
        if reset && self.busy {
            return Err(reject("OBJECT_BUSY", "请先结束当前拖动"));
        }
        let revision = self.revision() + 1;
        if revision > MAX_INTEGER {
            return Err(invalid("修订号超出可保存范围"));
        }
        doc["revision"] = revision.into();
        let entry = json!({"author":author,"label":label,"diff":diff,
            "transactionId":format!("tx-{revision}"),"revision":revision});
        // This is the only fallible side effect. Do not move either history
        // cursor, change the selection or expose a revision before it succeeds.
        let previous = (pages.is_none() && !reset).then_some(&self.doc);
        let list = pages.as_mut().unwrap_or(&mut self.pages);
        pages::checkpoint(&self.services, previous, &mut doc, list)
            .map_err(|e| reject("FILE_ERROR", &format!("未提交本次编辑，已保留原图。{e}")))?;
        if reset {
            self.reset_page_access();
        }
        if let Some(list) = pages {
            self.pages = list;
        }
        self.doc = doc;
        match action {
            Action::Edit(owner) => {
                self.history.push_back(HistoryEntry {
                    entry: entry.clone(),
                    owner,
                    change: inverse,
                });
                self.future.clear();
            }
            Action::Undo => {
                let old = self
                    .history
                    .pop_back()
                    .expect("undo validated before journal");
                self.future.push(HistoryEntry {
                    change: inverse,
                    ..old
                });
            }
            Action::Redo => {
                let old = self.future.pop().expect("redo validated before journal");
                self.history.push_back(HistoryEntry {
                    change: inverse,
                    ..old
                });
            }
        }
        if self.history.len() > MAX_HISTORY {
            self.history.pop_front();
        }
        self.events.push_back(entry.clone());
        if self.events.len() > MAX_EVENTS {
            self.events.pop_front();
        }
        let ids: HashSet<_> = all(&self.doc).map(id).collect();
        let remaining = self
            .selected
            .iter()
            .filter(|k| ids.contains(k.as_str()))
            .cloned()
            .collect();
        self.select(remaining);
        Ok(entry)
    }

    fn revert(&mut self, redo: bool, author: &str) -> Reply {
        let old = if redo {
            self.future.last()
        } else {
            self.history.back()
        }
        .ok_or_else(|| reject("NO_HISTORY", "没有可撤销的操作"))?;
        let next = self.replay(&old.change)?;
        let prefix = if redo { "重做" } else { "撤销" };
        let label = format!("{prefix} · {}", text(&old.entry["label"]));
        self.publish(
            next,
            author,
            &label,
            if redo { Action::Redo } else { Action::Undo },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_roundtrip_does_not_create_phantom_edits() {
        let mut doc =
            json!({"revision": 41.0, "coordinates": [-0.0, 25.0, 42.5, -3.0], "name":"42.0"});
        normalize_numbers(&mut doc);
        assert_eq!(
            doc,
            json!({"revision":41, "coordinates":[0,25,42.5,-3], "name":"42.0"})
        );
    }
}

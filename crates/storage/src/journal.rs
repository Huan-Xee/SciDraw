//! A complete Recovery.json plus a short, atomically replaced log. The log
//! belongs to the digest of exactly one base. Never acknowledge an edit until
//! the stage and its rename have completed. No extra copy of the board is kept.
use super::*;
use std::cell::RefCell;

const MAX_STEPS: usize = 24;
const MAX_LOG: usize = 256 * 1024;
const DAMAGED: &str = "恢复增量无法通过校验。";

fn sidecar(path: &Path) -> PathBuf {
    path.with_extension("delta")
}

#[derive(PartialEq)]
pub(super) struct Stamp(
    pub(super) u64,
    pub(super) u64,
    pub(super) u64,
    pub(super) i64,
    pub(super) i64,
);
#[cfg(unix)]
fn stamp(path: &Path) -> Option<Stamp> {
    let m = fs::symlink_metadata(path).ok()?;
    m.is_file()
        .then(|| Stamp(m.dev(), m.ino(), m.len(), m.mtime(), m.mtime_nsec()))
}
#[cfg(windows)]
fn stamp(path: &Path) -> Option<Stamp> {
    windows::stamp(&open(path).ok()?).ok()
}

struct Head {
    base: Stamp,
    key: String,
    revision: u64,
    document: String,
    board: String,
    steps: Vec<u8>,
    count: usize,
    fields: usize,
}

pub struct Recovery {
    path: PathBuf,
    head: RefCell<Option<Head>>,
}

impl Recovery {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            head: RefCell::new(None),
        }
    }

    /// previous refers only to the active page. It must be omitted for
    /// edits affecting inactive pages, load/restore, or a manifest change.
    pub fn commit(&self, previous: Option<&Value>, doc: &Value) -> Res<()> {
        let mut cell = self.head.borrow_mut();
        let revision = doc["revision"].as_u64().ok_or("工程修订号无效。")?;
        let board = doc["boards"][0]["id"].as_str().unwrap_or_default();
        let document = doc["documentId"].as_str().unwrap_or_default();
        if let (Some(prior), Some(head)) = (previous, cell.as_mut()) {
            if head.count < MAX_STEPS
                && head.revision.checked_add(1) == Some(revision)
                && prior["revision"] == head.revision
                && head.document == document
                && head.board == board
                && prior["boards"][0]["id"] == board
                && prior["documentId"] == document
                && stamp(&self.path).as_ref() == Some(&head.base)
                && self.write_small(head, prior, doc, revision)?
            {
                return Ok(());
            }
        }
        // First edit, page transition, structural edit or compaction.
        let body = checked_body(doc)?;
        write(&self.path, &body, Commit::Journal)?;
        // A crash here leaves an old log whose base will no longer match.
        let _ = fs::remove_file(sidecar(&self.path));
        *cell = stamp(&self.path).map(|base| Head {
            base,
            key: digest(&body),
            revision,
            document: document.into(),
            board: board.into(),
            count: 0,
            steps: Vec::new(),
            fields: field_bound(&body),
        });
        Ok(())
    }

    fn write_small(&self, head: &mut Head, prior: &Value, doc: &Value, revision: u64) -> Res<bool> {
        let Some(step) = difference(prior, doc) else {
            return Ok(false);
        };
        let mut data = head.steps.clone();
        serde_json::to_writer(&mut data, &step).map_err(err)?;
        data.push(b'\n');
        if data.len() > MAX_LOG || data.len() as u64 * 2 > head.base.2 {
            return Ok(false);
        }
        // The patch bytes exceed the possible growth of the original JSON.
        // Check archive limits before committing even the smallest patch.
        let upper = head.base.2 as usize + data.len();
        if upper > MAX as usize {
            return Ok(false);
        }
        validate_budget(doc, upper, head.fields + field_bound(&data))?;
        let mut bytes = format!("{}\n{}\n", head.key, digest(&data)).into_bytes();
        bytes.extend_from_slice(&data);
        write(&sidecar(&self.path), &bytes, Commit::Journal)?;
        head.count += 1;
        head.steps = data;
        head.revision = revision;
        Ok(true)
    }
}

// Keep the format small and easy to validate. A row insertion, deletion or
// reorder starts a new snapshot. Common position, label and style edits replace
// only the fields that changed, preserving embedded drawings byte for byte.
fn difference(old: &Value, new: &Value) -> Option<Value> {
    let mut fields = serde_json::Map::new();
    let mut rows = Vec::new();
    for (key, v) in new.as_object()? {
        if key == "pages" || old.get(key) == Some(v) {
            continue;
        }
        if matches!(key.as_str(), "nodes" | "edges") {
            let (before, after) = (old.get(key)?.as_array()?, v.as_array()?);
            if before.len() != after.len() {
                return None;
            }
            for (index, (a, b)) in before.iter().zip(after).enumerate() {
                if a == b {
                    continue;
                }
                if a["id"] != b["id"] {
                    return None;
                }
                let mut set = serde_json::Map::new();
                for (k, value) in b.as_object()? {
                    if a.get(k) != Some(value) {
                        set.insert(k.clone(), value.clone());
                    }
                }
                let drop: Vec<_> = a
                    .as_object()?
                    .keys()
                    .filter(|k| b.get(*k).is_none())
                    .collect();
                rows.push(json!([key, index, b["id"], set, drop]));
            }
        } else {
            fields.insert(key.clone(), v.clone());
        }
    }
    // Optional top-level fields (guides, groups) can disappear on undo.
    if old.as_object()?.keys().any(|k| new.get(k).is_none()) {
        return None;
    }
    Some(json!({"fields":fields,"rows":rows}))
}

fn replay(doc: &mut Value, step: &Value) -> Option<()> {
    let fields = step.get("fields")?.as_object()?;
    if fields.get("revision")?.as_u64()? != doc["revision"].as_u64()?.checked_add(1)? {
        return None;
    }
    for (k, v) in fields {
        if !matches!(
            k.as_str(),
            "revision" | "title" | "boards" | "groups" | "order" | "guides"
        ) {
            return None;
        }
        doc[k] = v.clone();
    }
    for change in step.get("rows")?.as_array()? {
        let key = change[0].as_str()?;
        if !matches!(key, "nodes" | "edges") {
            return None;
        }
        let i = usize::try_from(change[1].as_u64()?).ok()?;
        let row = doc.get_mut(key)?.get_mut(i)?;
        if row["id"] != change[2] {
            return None;
        }
        let row = row.as_object_mut()?;
        for v in change[4].as_array()? {
            row.remove(v.as_str()?);
        }
        row.extend(change[3].as_object()?.clone());
    }
    Some(())
}

pub fn read_recovery(path: &Path) -> Res<Option<Value>> {
    if !path.try_exists().map_err(err)? {
        return Ok(None);
    }
    let base = read(path)?;
    let mut doc: Value =
        serde_json::from_slice(&base).map_err(|_| "恢复记录无法解析，已保留原文件。")?;
    let delta = sidecar(path);
    if delta.try_exists().map_err(err)? {
        let log = read(&delta)?;
        let mut parts = log.splitn(3, |b| *b == b'\n');
        let key = parts.next().ok_or(DAMAGED)?;
        if key.len() != 64 {
            return Err(DAMAGED.into());
        }
        if key != digest(&base).as_bytes() {
            // Could be a crash after compaction or a damaged header.
            // Let the caller quarantine the sidecar and retry the base.
            return Err(DAMAGED.into());
        }
        let check = parts.next().ok_or(DAMAGED)?;
        let steps = parts.next().ok_or(DAMAGED)?;
        if steps.is_empty() || steps.len() > MAX_LOG || check != digest(steps).as_bytes() {
            return Err(DAMAGED.into());
        }
        let lines = steps
            .strip_suffix(b"\n")
            .ok_or(DAMAGED)?
            .split(|c| *c == b'\n');
        for (n, line) in lines.enumerate() {
            if n >= MAX_STEPS {
                return Err(DAMAGED.into());
            }
            let step = serde_json::from_slice(line).map_err(|_| DAMAGED)?;
            replay(&mut doc, &step).ok_or(DAMAGED)?;
        }
    }
    Ok(Some(doc))
}

pub fn clear_recovery(path: &Path) {
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(sidecar(path));
}

/// Isolate a corrupted delta without touching its known-good base.
pub fn quarantine_delta(path: &Path) -> Res<Option<PathBuf>> {
    let log = sidecar(path);
    if !log.try_exists().map_err(err)? {
        return Ok(None);
    }
    let damaged = log.with_file_name(format!("Recovery-damaged-{}.delta", Uuid::new_v4()));
    fs::rename(&log, &damaged).map_err(err)?;
    Ok(Some(damaged))
}

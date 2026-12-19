//! Inverse edits retain changed fields only. Row sets (nodes, edges, pages)
//! are matched by stable ID so deleting an item doesn't retain all later items.
use super::*;
use std::ops::Range;

pub(super) enum Patch {
    Replace(Value),
    Fields(Vec<(String, Option<Patch>)>),
    Items(Vec<(usize, Patch)>),
    Rows(Range<usize>, Vec<String>, HashMap<String, Patch>),
    Splice(Range<usize>, Vec<Value>),
}

impl Patch {
    /// Build a one-way delta restoring `prior` when applied to `now`.
    pub(super) fn inverse(prior: &Value, now: &Value) -> Self {
        match (prior, now) {
            (Value::Object(old), Value::Object(new)) => {
                let mut fields = vec![];
                for (name, value) in old {
                    let patch = match new.get(name) {
                        Some(next) if value == next => continue,
                        Some(next) => Self::inverse(value, next),
                        None => Self::Replace(value.clone()),
                    };
                    fields.push((name.clone(), Some(patch)));
                }
                for name in new.keys().filter(|k| !old.contains_key(*k)) {
                    fields.push((name.clone(), None));
                }
                Self::Fields(fields)
            }
            (Value::Array(old), Value::Array(new)) => {
                if old.len() == new.len() && old.iter().map(id).eq(new.iter().map(id)) {
                    return Self::Items(
                        old.iter()
                            .zip(new)
                            .enumerate()
                            .filter(|(_, (v, n))| v != n)
                            .map(|(i, (v, n))| (i, Self::inverse(v, n)))
                            .collect(),
                    );
                }
                if keyed(old) && keyed(new) {
                    let next: HashMap<_, _> = new.iter().map(|v| (id(v), v)).collect();
                    let mut restore = HashMap::new();
                    for v in old {
                        let patch = match next.get(id(v)) {
                            Some(n) if v == *n => continue,
                            Some(n) => Self::inverse(v, n),
                            None => Self::Replace(v.clone()),
                        };
                        restore.insert(id(v).to_owned(), patch);
                    }
                    let (prior, replace) = changed_range(old, new, |a, b| id(a) == id(b));
                    let keys = old[prior].iter().map(|v| id(v).to_owned()).collect();
                    return Self::Rows(replace, keys, restore);
                }
                // Primitive sequences such as drawing order and waypoints.
                let (prior, replace) = changed_range(old, new, Value::eq);
                Self::Splice(replace, old[prior].to_vec())
            }
            _ => Self::Replace(prior.clone()),
        }
    }

    pub(super) fn apply(&self, target: &mut Value) -> Reply<()> {
        let mismatch = || invalid("历史记录与当前文档不一致");
        match self {
            Self::Replace(v) => *target = v.clone(),
            Self::Fields(fields) => {
                let object = target.as_object_mut().ok_or_else(mismatch)?;
                for (key, patch) in fields {
                    if let Some(patch) = patch {
                        patch.apply(object.entry(key).or_insert(Value::Null))?;
                    } else {
                        object.remove(key);
                    }
                }
            }
            Self::Items(changes) => {
                for (index, patch) in changes {
                    patch.apply(target.get_mut(*index).ok_or_else(mismatch)?)?;
                }
            }
            Self::Rows(replace, prior, changed) => {
                let rows = target.as_array_mut().ok_or_else(mismatch)?;
                if replace.end > rows.len() {
                    return Err(mismatch());
                }
                let mut order: Vec<_> = rows.iter().map(|v| id(v).to_owned()).collect();
                order.splice(replace.clone(), prior.iter().cloned());
                let mut current: HashMap<_, _> =
                    rows.drain(..).map(|v| (id(&v).to_owned(), v)).collect();
                for key in order {
                    let mut row = current.remove(&key).unwrap_or(Value::Null);
                    if let Some(patch) = changed.get(&key) {
                        patch.apply(&mut row)?;
                    }
                    if id(&row) != key {
                        return Err(mismatch());
                    }
                    rows.push(row);
                }
            }
            Self::Splice(replace, prior) => {
                let values = target.as_array_mut().ok_or_else(mismatch)?;
                if replace.end > values.len() {
                    return Err(mismatch());
                }
                values.splice(replace.clone(), prior.iter().cloned());
            }
        }
        Ok(())
    }
}

// A single insertion/deletion stores only the touched IDs, even when the
// order of thousands of other nodes shifts by one.
fn changed_range(
    old: &[Value],
    new: &[Value],
    same: fn(&Value, &Value) -> bool,
) -> (Range<usize>, Range<usize>) {
    let start = old.iter().zip(new).take_while(|(a, b)| same(a, b)).count();
    let tail = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take_while(|(a, b)| same(a, b))
        .count();
    (start..old.len() - tail, start..new.len() - tail)
}

fn keyed(rows: &[Value]) -> bool {
    let mut keys = HashSet::new();
    rows.iter().all(|r| !id(r).is_empty() && keys.insert(id(r)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_one_node_retains_only_its_changed_coordinate() {
        let before = json!({"nodes":[{"id":"a","frameMm":{"x":2,"w":20},"snapshot":{"parts":["x".repeat(100000)]}},{"id":"b"}]});
        let mut after = before.clone();
        after["nodes"][0]["frameMm"]["x"] = 4.into();
        let patch = Patch::inverse(&before, &after);
        let mut leaf = &patch;
        for key in ["nodes", "frameMm", "x"] {
            let Patch::Fields(fields) = leaf else {
                panic!()
            };
            assert_eq!(fields.len(), 1);
            assert_eq!(fields[0].0, key);
            leaf = fields[0].1.as_ref().unwrap();
            if key == "nodes" {
                let Patch::Items(rows) = leaf else { panic!() };
                assert_eq!(rows.len(), 1);
                leaf = &rows[0].1;
            }
        }
        assert!(matches!(leaf,Patch::Replace(i) if *i==2));
        patch.apply(&mut after).unwrap();
        assert_eq!(after, before);
    }

    #[test]
    fn structural_changes_roundtrip_by_identity() {
        let a = json!({"order":["a","b","c"],"rows":[{"id":"a","v":1},{"id":"b"},{"id":"c"}],"x":{"a":[],"b":null}});
        let b = json!({"order":["c","d","a"],"rows":[{"id":"c"},{"id":"d"},{"id":"a","v":2}],"x":{"a":[5,6],"c":null}});
        for (prior, now) in [(&a, &b), (&b, &a)] {
            let mut value = now.clone();
            Patch::inverse(prior, now).apply(&mut value).unwrap();
            assert_eq!(&value, prior);
        }
    }

    #[test]
    fn inserting_a_row_does_not_retain_the_rest_of_the_order() {
        let prior = json!([{"id":"a"},{"id":"b","x":1},{"id":"c"}]);
        let mut now = json!([{"id":"a"},{"id":"new"},{"id":"b","x":2},{"id":"c"}]);
        let patch = Patch::inverse(&prior, &now);
        let Patch::Rows(range, keys, changed) = &patch else {
            panic!()
        };
        assert_eq!(*range, 1..2);
        assert!(keys.is_empty());
        assert_eq!(changed.len(), 1);
        assert!(changed.contains_key("b"));
        patch.apply(&mut now).unwrap();
        assert_eq!(now, prior);
    }
}

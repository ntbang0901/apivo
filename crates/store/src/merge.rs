//! Merges two different edits of the same item.

use std::{borrow::Cow, collections::HashSet};

use serde_json::{Map, Value};

use crate::{
    Content, DatasetDoc, Doc, LinkPart, SPEC_KEY,
    doc::{join_marks, same_check},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Merged {
    /// Holds every change that does not clash. Where they clash, `mine` is kept.
    pub doc: Doc,
    /// The parts both sides changed differently, for example `url` or `headers`.
    pub conflicts: Vec<String>,
}

/// `base` is the version both sides started editing from.
pub fn merge(base: &Doc, mine: &Doc, theirs: &Doc) -> Result<Merged, serde_json::Error> {
    // Different kinds have different fields; mixing them would drop one side's text where nobody
    // reads it.
    if theirs.kind() != mine.kind() {
        let (doc, conflicts) = if mine == base {
            (theirs, vec![])
        } else if theirs == base {
            (mine, vec![])
        } else {
            (mine, vec!["kind".to_owned()])
        };
        return Ok(Merged {
            doc: doc.clone(),
            conflicts,
        });
    }
    let theirs = &*without_replaced_parts(base, mine, theirs);
    let read = |doc: &Doc| match serde_json::to_value(doc)? {
        Value::Object(map) => Ok(map),
        _ => Ok::<_, serde_json::Error>(Map::new()),
    };
    let mut sides = (read(base)?, read(mine)?, read(theirs)?);
    settle_marks(&sides.0, &mut sides.1, &mut sides.2);
    let mut conflicts = vec![];
    let doc = objects(&sides.0, &sides.1, &sides.2, &mut |key| {
        conflicts.push(key.to_owned());
    });
    Ok(Merged {
        doc: serde_json::from_value(Value::Object(doc))?,
        conflicts,
    })
}

/// Like [`merge`], but multi-line text (body, script, description) edited on different lines by the
/// two sides is merged line by line first.
pub fn merge_lines(base: &Doc, mine: &Doc, theirs: &Doc) -> Result<Merged, serde_json::Error> {
    if mine.kind() != theirs.kind() || base.kind() != mine.kind() {
        return merge(base, mine, theirs);
    }
    let read = serde_json::to_value::<&Doc>;
    let (mut left, mut right) = (read(mine)?, read(theirs)?);
    join_lines(&read(base)?, &mut left, &mut right);
    let (left, right) = (
        serde_json::from_value(left)?,
        serde_json::from_value(right)?,
    );
    merge(base, &left, &right)
}

/// [`merge_lines`] on the content exactly as in the file, so unknown keys at any depth survive the
/// merge. Without a base, the base counts as an empty item: wherever the two sides differ, ask.
pub fn merge_content(
    base: Option<&Content>,
    mine: &Content,
    theirs: &Content,
) -> (Content, Vec<String>) {
    // Different kinds have different fields; mixing them would drop one side's text where nobody
    // reads it.
    if mine.get("kind") != theirs.get("kind") {
        return if base == Some(mine) {
            (theirs.clone(), vec![])
        } else if base == Some(theirs) {
            (mine.clone(), vec![])
        } else {
            (mine.clone(), vec!["kind".to_owned()])
        };
    }
    let blank;
    let base = match base {
        Some(base) => base,
        None => {
            blank = mine
                .get("kind")
                .map(|kind| ("kind".to_owned(), kind.clone()))
                .into_iter()
                .collect();
            &blank
        }
    };
    // When each machine saves its first header preset, keep both rather than choosing one list.
    let mut base = Cow::Borrowed(base);
    let presets = "headerPresets";
    if mine.get("kind").and_then(Value::as_str) == Some("workspace")
        && !base.contains_key(presets)
        && (mine.contains_key(presets) && theirs.contains_key(presets))
    {
        base.to_mut().insert(presets.into(), Value::Array(vec![]));
    }
    let base = base.as_ref();
    let mut left = Value::Object(mine.clone());
    let mut right = Value::Object(theirs.clone());
    if base.get("kind") == mine.get("kind") {
        join_lines(&Value::Object(base.clone()), &mut left, &mut right);
    }
    let (Value::Object(mut left), Value::Object(mut right)) = (left, right) else {
        return (mine.clone(), vec![]);
    };
    settle_marks(base, &mut left, &mut right);
    let mut conflicts = vec![];
    let merged = objects(base, &left, &right, &mut |key| {
        conflicts.push(key.to_owned())
    });
    // Each side adding a view of the same name, merged row by row, would give a dataset that cannot
    // be saved.
    if conflicts.is_empty() && names_clash(&merged) {
        return (mine.clone(), vec!["views".to_owned()]);
    }
    (merged, conflicts)
}

/// The record of where an item came from is the app's own, so it is never put to the user.
fn settle_marks(
    base: &Map<String, Value>,
    mine: &mut Map<String, Value>,
    theirs: &mut Map<String, Value>,
) {
    let (Some(one), Some(other)) = (mine.get(SPEC_KEY), theirs.get(SPEC_KEY)) else {
        return;
    };
    let known = base.get(SPEC_KEY);
    if one == other || Some(one) == known || Some(other) == known {
        return;
    }
    let joined = join_marks(one, other);
    mine.insert(SPEC_KEY.into(), joined.clone());
    theirs.insert(SPEC_KEY.into(), joined);
}

fn names_clash(content: &Content) -> bool {
    if content.get("kind").and_then(Value::as_str) != Some("dataset") {
        return false;
    }
    serde_json::from_value::<DatasetDoc>(Value::Object(content.clone()))
        .is_ok_and(|doc| doc.name_clash().is_some())
}

fn join_lines(base: &Value, mine: &mut Value, theirs: &mut Value) {
    match (base, mine, theirs) {
        (Value::Object(base), Value::Object(mine), Value::Object(theirs)) => {
            for (key, base) in base {
                if let (Some(mine), Some(theirs)) = (mine.get_mut(key), theirs.get_mut(key)) {
                    join_lines(base, mine, theirs);
                }
            }
        }
        (Value::String(base), Value::String(mine), Value::String(theirs))
            if base.contains('\n') && mine != theirs && base != mine && base != theirs =>
        {
            let merge =
                similar::TextMerge::from_lines(base.as_str(), mine.as_str(), theirs.as_str());
            if !merge.is_conflicted() {
                let whole = merge.to_string();
                drop(merge);
                mine.clone_from(&whole);
                *theirs = whole;
            }
        }
        _ => {}
    }
}

/// A part of a linked copy that was just written separately in `mine` no longer follows the
/// original. However the original changes that part, it is not both sides editing it.
fn without_replaced_parts<'a>(base: &Doc, mine: &Doc, theirs: &'a Doc) -> Cow<'a, Doc> {
    let (Doc::Request(base), Doc::Request(mine), Doc::Request(file)) = (base, mine, theirs) else {
        return Cow::Borrowed(theirs);
    };
    if [base, mine, file].iter().any(|doc| doc.link.is_none()) {
        return Cow::Borrowed(theirs);
    }
    let mut file = file.clone();
    for part in LinkPart::ALL {
        let is_replaced = mine.writes(*part) && !base.writes(*part) && !file.writes(*part);
        if is_replaced {
            part.copy(base, &mut file);
        }
    }
    Cow::Owned(Doc::Request(file))
}

/// Both sides changed the same place in two different ways.
pub(crate) struct Clash;

/// `None` means there is nothing here, or it was deleted.
pub(crate) type Side<'a> = Option<&'a Value>;

fn values(base: Side, mine: Side, theirs: Side) -> Result<Option<Value>, Clash> {
    if mine == theirs || theirs == base {
        return Ok(mine.cloned());
    }
    if mine == base {
        return Ok(theirs.cloned());
    }
    match (base, mine, theirs) {
        (Some(Value::Object(base)), Some(Value::Object(mine)), Some(Value::Object(theirs))) => {
            // Body and authorization: each type uses different fields, so mixing two types gives
            // nothing.
            if base.get("type") != mine.get("type") || base.get("type") != theirs.get("type") {
                return Err(Clash);
            }
            let mut clashed = false;
            let merged = objects(base, mine, theirs, &mut |_| clashed = true);
            if clashed {
                Err(Clash)
            } else {
                Ok(Some(Value::Object(merged)))
            }
        }
        (Some(Value::Array(base)), Some(Value::Array(mine)), Some(Value::Array(theirs))) => {
            lists(base, mine, theirs).map(|list| Some(Value::Array(list)))
        }
        _ => Err(Clash),
    }
}

fn objects(
    base: &Map<String, Value>,
    mine: &Map<String, Value>,
    theirs: &Map<String, Value>,
    clash: &mut dyn FnMut(&str),
) -> Map<String, Value> {
    let added = theirs.keys().filter(|key| !mine.contains_key(*key));
    let mut merged = Map::new();
    for key in mine.keys().chain(added) {
        let value = values(base.get(key), mine.get(key), theirs.get(key)).unwrap_or_else(|_| {
            clash(key);
            mine.get(key).cloned()
        });
        if let Some(value) = value {
            merged.insert(key.clone(), value);
        }
    }
    merged
}

/// Merged by each row's ID or name, so two sides editing two headers do not clash.
fn lists(base: &[Value], mine: &[Value], theirs: &[Value]) -> Result<Vec<Value>, Clash> {
    let (base, mine, theirs) = (Rows::of(base)?, Rows::of(mine)?, Rows::of(theirs)?);
    // Both renaming the same row looks like both deleting it and each adding another row.
    let both_dropped = (base.names.iter()).any(|name| !mine.has(name) && !theirs.has(name));
    if both_dropped && mine.adds_to(&base) && theirs.adds_to(&base) {
        return Err(Clash);
    }
    let shared = |rows: &Rows| -> Vec<String> {
        let everywhere = |name: &&String| base.has(name) && mine.has(name) && theirs.has(name);
        rows.names.iter().filter(everywhere).cloned().collect()
    };
    let (first, second) = if shared(&mine) == shared(&base) {
        (&theirs, &mine)
    } else if shared(&theirs) == shared(&base) || shared(&mine) == shared(&theirs) {
        (&mine, &theirs)
    } else {
        return Err(Clash);
    };
    let mut merged = vec![];
    for name in woven(first, second) {
        merged.extend(values(base.get(&name), mine.get(&name), theirs.get(&name))?);
    }
    Ok(merged)
}

/// The order of `first`; a row only in `second` goes right after the row it used to follow.
pub(crate) fn woven(first: &Rows, second: &Rows) -> Vec<String> {
    let mut names = first.names.clone();
    let mut at = 0;
    for name in &second.names {
        at = match names.iter().position(|known| known == name) {
            Some(place) => place + 1,
            None => {
                names.insert(at, name.clone());
                at + 1
            }
        };
    }
    names
}

pub(crate) struct Rows<'a> {
    rows: &'a [Value],
    names: Vec<String>,
}

impl<'a> Rows<'a> {
    /// With duplicate names there is no telling which row matches which.
    pub(crate) fn of(rows: &'a [Value]) -> Result<Self, Clash> {
        let name = |row: &Value| match row {
            Value::String(text) => Some(text.clone()),
            // Examples have IDs, so one side renaming while the other edits the content is still
            // the same example.
            Value::Object(row) => same_check(row).or_else(|| {
                let id = row.get("id").filter(|id| **id != "");
                id.or(row.get("name"))?.as_str().map(str::to_owned)
            }),
            _ => None,
        };
        let names: Vec<String> = rows.iter().map(name).collect::<Option<_>>().ok_or(Clash)?;
        let distinct: HashSet<&String> = names.iter().collect();
        if distinct.len() < names.len() {
            return Err(Clash);
        }
        Ok(Self { rows, names })
    }

    fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub(crate) fn get(&self, name: &str) -> Side<'a> {
        let at = self.names.iter().position(|known| known == name)?;
        self.rows.get(at)
    }

    /// Names of the rows `other` has too, in this order.
    pub(crate) fn shared_with(&self, other: &Self) -> Vec<&str> {
        let names = self.names.iter().map(String::as_str);
        names.filter(|name| other.has(name)).collect()
    }

    fn adds_to(&self, base: &Self) -> bool {
        self.names.iter().any(|name| !base.has(name))
    }
}

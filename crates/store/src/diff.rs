//! The differences between two versions of an item, named by what the user sees rather than by YAML
//! lines.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use similar::{ChangeTag, TextDiff};
use ts_rs::TS;

use crate::{CheckDoc, Doc, describe_check, doc::same_check};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PartChangeKind {
    Added,
    Removed,
    Changed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PartChange {
    /// Key in the file, such as `headers` or `body`.
    pub part: String,
    pub kind: PartChangeKind,
    /// The row or entry that changed: a header, variable or example name, a settings key.
    pub name: Option<String>,
    /// Number of differing lines, for entries that are multi-line text.
    pub lines: Option<u32>,
}

/// What differs between `old` and `new`, in the order of the sections in the file.
pub fn diff(old: &Doc, new: &Doc) -> Vec<PartChange> {
    let (Ok(Value::Object(old)), Ok(Value::Object(new))) =
        (serde_json::to_value(old), serde_json::to_value(new))
    else {
        return vec![];
    };
    let mut found = vec![];
    for key in keys(&old, &new) {
        let (before, after) = (old.get(key), new.get(key));
        if key == "kind" || same(before, after) {
            continue;
        }
        part(&mut found, key, before, after);
    }
    found
}

fn keys<'a>(old: &'a Map<String, Value>, new: &'a Map<String, Value>) -> Vec<&'a String> {
    let added = old.keys().filter(|key| !new.contains_key(*key));
    new.keys().chain(added).collect()
}

/// Absent, `null`, empty text and an empty list all mean nothing is set.
fn is_empty(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(text)) => text.is_empty(),
        Some(Value::Array(list)) => list.is_empty(),
        Some(Value::Object(map)) => map.is_empty(),
        Some(_) => false,
    }
}

fn same(old: Option<&Value>, new: Option<&Value>) -> bool {
    old == new || (is_empty(old) && is_empty(new))
}

fn kind_of(old: Option<&Value>, new: Option<&Value>) -> PartChangeKind {
    if is_empty(old) {
        PartChangeKind::Added
    } else if is_empty(new) {
        PartChangeKind::Removed
    } else {
        PartChangeKind::Changed
    }
}

fn part(found: &mut Vec<PartChange>, key: &str, old: Option<&Value>, new: Option<&Value>) {
    let mut push = |kind, name: Option<String>, lines| {
        found.push(PartChange {
            part: key.to_owned(),
            kind,
            name,
            lines,
        });
    };
    let sample = new.or(old);
    match sample {
        Some(Value::Array(_)) => {
            rows(old, new, &mut |kind, name| push(kind, name, None));
        }
        // When the body or authorization type changes, comparing field by field across two types
        // only confuses.
        Some(Value::Object(_)) if type_changed(old, new) => {
            let kind = new.and_then(|new| new.get("type")).and_then(Value::as_str);
            push(kind_of(old, new), kind.map(str::to_owned), None);
        }
        Some(Value::Object(_)) => {
            let empty = Map::new();
            let before = old.and_then(Value::as_object).unwrap_or(&empty);
            let after = new.and_then(Value::as_object).unwrap_or(&empty);
            for sub in keys(before, after) {
                let (old, new) = (before.get(sub), after.get(sub));
                if same(old, new) || sub == "type" {
                    continue;
                }
                let name = Some(sub.clone());
                match new.or(old) {
                    Some(Value::Array(_)) if !is_words(old, new) => {
                        rows(old, new, &mut |kind, row| {
                            push(kind, row.or_else(|| name.clone()), None);
                        })
                    }
                    _ => push(kind_of(old, new), name, changed_lines(old, new)),
                }
            }
        }
        _ => push(kind_of(old, new), None, changed_lines(old, new)),
    }
}

/// Lists of words, such as ciphers or disabled TLS versions. Naming single words would not say
/// which list they belong to.
fn is_words(old: Option<&Value>, new: Option<&Value>) -> bool {
    let lists = [old, new].into_iter().flatten().filter_map(Value::as_array);
    lists.flatten().all(Value::is_string)
}

fn type_changed(old: Option<&Value>, new: Option<&Value>) -> bool {
    let kind = |value: Option<&Value>| value?.get("type")?.as_str().map(str::to_owned);
    kind(old) != kind(new)
}

fn changed_lines(old: Option<&Value>, new: Option<&Value>) -> Option<u32> {
    fn text(value: Option<&Value>) -> Option<&str> {
        match value {
            None | Some(Value::Null) => Some(""),
            Some(Value::String(text)) => Some(text),
            Some(_) => None,
        }
    }
    let (old, new) = (text(old)?, text(new)?);
    if !old.contains('\n') && !new.contains('\n') {
        return None;
    }
    let (mut gone, mut came) = (0, 0);
    for change in TextDiff::from_lines(old, new).iter_all_changes() {
        match change.tag() {
            ChangeTag::Delete => gone += 1,
            ChangeTag::Insert => came += 1,
            ChangeTag::Equal => {}
        }
    }
    Some(gone.max(came))
}

/// The test name of a check row, which is what the user sees in results.
fn check_title(row: &Value) -> String {
    let row = serde_json::from_value::<CheckDoc>(row.clone());
    row.map(|row| describe_check(&row, &[]).title)
        .unwrap_or_default()
}

/// A row is identified by ID, or else by name. Rows with the same name are counted in order of
/// appearance.
fn labelled(list: Option<&Value>) -> Vec<((String, usize), String, &Value)> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let list = list.and_then(Value::as_array).map(Vec::as_slice);
    list.unwrap_or_default()
        .iter()
        .map(|row| {
            let field = |key| {
                row.get(key)
                    .and_then(Value::as_str)
                    .filter(|text| !text.is_empty())
            };
            let check = row.as_object().and_then(same_check);
            let label = match row {
                Value::String(text) => text.clone(),
                row if check.is_some() => check_title(row),
                _ => field("name").unwrap_or_default().to_owned(),
            };
            let key = check
                .or_else(|| field("id").map(str::to_owned))
                .unwrap_or_else(|| label.clone());
            let times = seen.entry(key.clone()).or_default();
            *times += 1;
            ((key, *times), label, row)
        })
        .collect()
}

fn rows(
    old: Option<&Value>,
    new: Option<&Value>,
    push: &mut dyn FnMut(PartChangeKind, Option<String>),
) {
    let (old, new) = (labelled(old), labelled(new));
    let before: HashMap<_, _> = old.iter().map(|(key, _, row)| (key, *row)).collect();
    let after: HashSet<_> = new.iter().map(|(key, ..)| key).collect();
    let mut told = false;
    let mut tell = |kind, label: &str| {
        told = true;
        push(
            kind,
            Some(label.to_owned()).filter(|label| !label.is_empty()),
        );
    };
    for (key, label, row) in &new {
        match before.get(key) {
            None => tell(PartChangeKind::Added, label),
            Some(was) if was != row => tell(PartChangeKind::Changed, label),
            Some(_) => {}
        }
    }
    for (key, label, _) in &old {
        if !after.contains(key) {
            tell(PartChangeKind::Removed, label);
        }
    }
    // No row changed but the list still differs: only the order changed.
    if !told {
        push(PartChangeKind::Changed, None);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn told(old: Value, new: Value) -> Vec<(String, PartChangeKind, Option<String>, Option<u32>)> {
        let read = |mut value: Value| {
            if value.get("kind").is_none() {
                value["kind"] = "request".into();
            }
            serde_json::from_value::<Doc>(value).unwrap()
        };
        diff(&read(old), &read(new))
            .into_iter()
            .map(|change| (change.part, change.kind, change.name, change.lines))
            .collect()
    }

    fn line(
        part: &str,
        kind: PartChangeKind,
        name: Option<&str>,
        lines: Option<u32>,
    ) -> (String, PartChangeKind, Option<String>, Option<u32>) {
        (part.into(), kind, name.map(str::to_owned), lines)
    }

    use PartChangeKind::{Added, Changed, Removed};

    #[test]
    fn rows_are_named_and_text_counts_its_lines() {
        let old = json!({
            "method": "GET",
            "headers": [{"name": "Accept", "value": "a"}, {"name": "X-Old", "value": "1"}],
            "body": {"type": "json", "text": "{\n  \"a\": 1,\n  \"b\": 2\n}"},
        });
        let new = json!({
            "method": "POST",
            "headers": [{"name": "Accept", "value": "b"}, {"name": "X-Trace", "value": "1"}],
            "body": {"type": "json", "text": "{\n  \"a\": 3,\n  \"b\": 4\n}"},
        });
        assert_eq!(
            told(old, new),
            [
                line("method", Changed, None, None),
                line("headers", Changed, Some("Accept"), None),
                line("headers", Added, Some("X-Trace"), None),
                line("headers", Removed, Some("X-Old"), None),
                line("body", Changed, Some("text"), Some(2)),
            ]
        );
    }

    #[test]
    fn a_new_kind_of_body_or_auth_is_one_change() {
        let old = json!({"body": {"type": "json", "text": "{}"}});
        let new = json!({"auth": {"type": "bearer", "token": "{{t}}"}, "body": {"type": "text", "text": "a"}});
        assert_eq!(
            told(old, new),
            [
                line("auth", Added, Some("bearer"), None),
                line("body", Changed, Some("text"), None),
            ]
        );
    }

    #[test]
    fn settings_examples_tags_and_unknown_keys_have_names() {
        let old = json!({
            "tags": ["a", "b"],
            "settings": {"timeoutMs": 5},
            "examples": [{"id": "1", "name": "OK"}],
            "la": 1,
        });
        let new = json!({
            "tags": ["b", "a"],
            "settings": {"timeoutMs": 5, "verifyTls": false},
            "examples": [{"id": "1", "name": "Success"}],
        });
        assert_eq!(
            told(old, new),
            [
                line("tags", Changed, None, None),
                line("settings", Added, Some("verifyTls"), None),
                line("examples", Changed, Some("Success"), None),
                line("la", Removed, None, None),
            ]
        );
    }

    /// Saying "TLSv1 added" would read as if it had just been turned on, when the list is of
    /// disabled versions.
    #[test]
    fn a_list_of_words_inside_a_part_is_told_by_its_own_name() {
        let old = json!({"settings": {"disabledTls": ["TLSv1"]}});
        let new = json!({"settings": {"disabledTls": ["TLSv1", "TLSv1_1"], "ciphers": ["A"]}});
        assert_eq!(
            told(old, new),
            [
                line("settings", Changed, Some("disabledTls"), None),
                line("settings", Added, Some("ciphers"), None),
            ]
        );
    }

    #[test]
    fn a_websocket_is_told_by_its_messages_and_connection() {
        let old = json!({
            "kind": "websocket",
            "message": {"type": "json", "text": "{\n  \"a\": 1\n}"},
            "messages": [{"id": "1", "name": "Sign up", "text": "a"}],
            "connection": {"protocols": ["v1"]},
        });
        let new = json!({
            "kind": "websocket",
            "message": {"type": "json", "text": "{\n  \"a\": 2\n}"},
            "messages": [{"id": "1", "name": "Sign up", "text": "b"}, {"id": "2", "name": "Stop", "text": "c"}],
            "connection": {"protocols": ["v2"], "maxMessageMb": 5},
        });
        assert_eq!(
            told(old, new),
            [
                line("message", Changed, Some("text"), Some(1)),
                line("messages", Changed, Some("Sign up"), None),
                line("messages", Added, Some("Stop"), None),
                line("connection", Changed, Some("protocols"), None),
                line("connection", Added, Some("maxMessageMb"), None),
            ]
        );
    }

    #[test]
    fn check_rows_are_told_by_what_they_check() {
        let row =
            |check: &str, is: &str, value: &str| json!({"check": check, "is": is, "value": value});
        let named =
            json!({"check": "json", "path": "$.a", "is": "exists", "name": "Has an order ID"});
        let old = json!({"checks": [row("status", "equals", "200"), row("time", "less", "500")]});
        let new = json!({"checks": [row("status", "equals", "201"), named]});
        assert_eq!(
            told(old, new),
            [
                line("checks", Changed, Some("Status code equals 201"), None),
                line("checks", Added, Some("Has an order ID"), None),
                line("checks", Removed, Some("Time is under 500 ms"), None),
            ]
        );
    }

    #[test]
    fn equal_documents_have_nothing_to_tell() {
        let doc = json!({"url": "u", "params": []});
        assert!(told(doc.clone(), doc).is_empty());
    }
}

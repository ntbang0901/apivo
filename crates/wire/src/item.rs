use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

/// The content of an item: it has "kind", and no "id", "order" or secret values.
pub type Content = Map<String, Value>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Place {
    pub parent: Option<String>,
    pub order: i64,
}

/// One change to an item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Op {
    pub id: String,
    pub kind: String,
    /// The numbers the client last saw, separately for the content and for the position.
    #[serde(default)]
    pub base_content: Option<i64>,
    #[serde(default)]
    pub base_place: Option<i64>,
    #[serde(default)]
    pub content: Option<Content>,
    #[serde(default)]
    pub place: Option<Place>,
    #[serde(default)]
    pub delete: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    #[serde(rename_all = "camelCase")]
    Done {
        content_rev: i64,
        place_rev: i64,
    },
    Stale,
    ParentGone,
    Cycle,
    HasChildren,
    /// Visible, but this act is not allowed.
    Denied,
    /// This ID already exists somewhere the sender cannot see.
    Taken,
    /// The pack asked for all or nothing, and another item was refused.
    Skipped,
    /// This pack can never be accepted, see [`fault`].
    Invalid,
}

/// Two machines changed the same place: both versions are kept until someone chooses.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Question {
    pub id: String,
    pub item: String,
    pub fields: Vec<String>,
    pub mine: Content,
    pub theirs: Content,
    #[serde(default)]
    pub seq: i64,
    /// Pushed, it means answered; pulled, it means someone else answered.
    #[serde(default)]
    pub settled: bool,
    /// Which version of the item's content that machine had when it answered.
    #[serde(default)]
    pub on: i64,
}

/// What happens to a question (or an answer) carried in a pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Asked {
    Done,
    /// The sender may not edit that item.
    Refused,
    /// The item's content in the same pack could not go in yet, so the question did not either.
    Later,
    /// The content changed after the answer was given, so the question stays open.
    Open,
}

/// SHA-256 of the JSON with keys sorted at every level, so key order never makes two contents
/// differ.
pub fn digest(content: &Content) -> [u8; 32] {
    let mut text = String::new();
    write_sorted_object(content, &mut text);
    Sha256::digest(text.as_bytes()).into()
}

fn write_sorted_object(map: &Content, out: &mut String) {
    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort_unstable();
    out.push('{');
    for (n, key) in keys.into_iter().enumerate() {
        if n > 0 {
            out.push(',');
        }
        out.push_str(&Value::from(key.as_str()).to_string());
        out.push(':');
        write_sorted(&map[key], out);
    }
    out.push('}');
}

fn write_sorted(value: &Value, out: &mut String) {
    match value {
        Value::Object(map) => write_sorted_object(map, out),
        Value::Array(list) => {
            out.push('[');
            for (n, item) in list.iter().enumerate() {
                if n > 0 {
                    out.push(',');
                }
                write_sorted(item, out);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

const LONGEST_ID: usize = 100;

fn is_id(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= LONGEST_ID
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
}

/// Whether any secret variable carries a value. The only value allowed is a whole reference to the
/// vault, like the app's `Variable::vault_item`.
pub fn holds_secret(content: &Content) -> bool {
    let Some(Value::Array(variables)) = content.get("variables") else {
        return false;
    };
    variables.iter().any(|variable| {
        let secret = !matches!(
            variable.get("secret"),
            None | Some(Value::Null | Value::Bool(false))
        );
        let harmless = match variable.get("value") {
            None | Some(Value::Null) => true,
            Some(Value::String(text)) => text.is_empty() || is_vault_reference(text),
            Some(_) => false,
        };
        secret && !harmless
    })
}

fn is_vault_reference(text: &str) -> bool {
    let name = text.trim().strip_prefix("{{vault:");
    name.and_then(|rest| rest.strip_suffix("}}"))
        .is_some_and(|name| !name.is_empty() && !name.contains(['{', '}']))
}

/// Why this change can never be accepted, however often it is sent.
pub fn fault(op: &Op) -> Option<&'static str> {
    let parent = op.place.as_ref().and_then(|place| place.parent.as_deref());
    if !is_id(&op.id) || parent.is_some_and(|parent| !is_id(parent)) {
        return Some(
            "an ID may only hold unaccented letters, digits, dashes and dots, up to 100 \
            characters",
        );
    }
    if !is_id(&op.kind) {
        return Some("unknown item kind");
    }
    let content = op.content.as_ref()?;
    if content.get("kind").and_then(Value::as_str) != Some(op.kind.as_str()) {
        return Some("the content has no kind, or its kind does not match");
    }
    if holds_secret(content) {
        return Some("a secret variable must not carry a value");
    }
    None
}

#[cfg(test)]
mod tests;

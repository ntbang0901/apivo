use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{AuthDoc, CheckDoc, ExampleDoc, Field, LinkDoc, Scripts, SendSettings};
use crate::{
    compact,
    tree::{id_from, new_id},
};

/// An HTTP request as the user wrote it, with `{{variable}}` still in place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RequestDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    /// When set, the content here has already been assembled from the original.
    #[serde(skip_serializing_if = "compact::none")]
    #[ts(optional = nullable)]
    pub link: Option<LinkDoc>,
    /// Markdown.
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub tags: Vec<String>,
    pub method: String,
    /// Without the part after `?`: that lives in `params`.
    #[serde(deserialize_with = "super::text")]
    pub url: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub params: Vec<Field>,
    /// Values for the `:name` segments in the URL.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub path_params: Vec<Field>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub headers: Vec<Field>,
    /// `null` takes that of the folder or collection holding the request.
    #[serde(skip_serializing_if = "compact::none")]
    pub auth: Option<AuthDoc>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub body: BodyDoc,
    /// Other named bodies, to switch between when trying several cases.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub saved_bodies: Vec<SavedBody>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub scripts: Scripts,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub checks: Vec<CheckDoc>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub settings: SendSettings,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub examples: Vec<ExampleDoc>,
    /// Unknown keys in the file. Kept so saving from the app does not delete what the user added.
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

impl Default for RequestDoc {
    fn default() -> Self {
        Self {
            name: String::new(),
            link: None,
            description: String::new(),
            tags: vec![],
            method: "GET".into(),
            url: String::new(),
            params: vec![],
            path_params: vec![],
            headers: vec![],
            auth: None,
            body: BodyDoc::default(),
            saved_bodies: vec![],
            scripts: Scripts::default(),
            checks: vec![],
            settings: SendSettings::default(),
            examples: vec![],
            extra: Map::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum BodyKind {
    #[default]
    None,
    Json,
    Xml,
    Html,
    JavaScript,
    Text,
    /// `application/x-www-form-urlencoded`.
    Form,
    Multipart,
    /// The whole body is the content of one file.
    File,
    GraphQl,
}

/// The request body. Only the part matching `type` is sent; the others are kept so the user can
/// switch types without losing what they typed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct BodyDoc {
    #[serde(rename = "type")]
    pub kind: BodyKind,
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub text: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub form: Vec<Field>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub parts: Vec<PartDoc>,
    /// A path, relative to the workspace folder when it is relative.
    #[serde(skip_serializing_if = "compact::blank")]
    pub file: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub query: String,
    /// JSON as typed, possibly with `{{variable}}`.
    #[serde(skip_serializing_if = "compact::blank")]
    pub variables: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub operation_name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedBody {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    pub body: BodyDoc,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum PartKind {
    #[default]
    Text,
    File,
}

/// One part of a `multipart/form-data` body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct PartDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(rename = "type", skip_serializing_if = "compact::is_default")]
    pub kind: PartKind,
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub value: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub files: Vec<String>,
    /// File content as base64, when the collection carries the content instead of a path. Ignored
    /// once a file on this machine is chosen.
    #[serde(skip_serializing_if = "compact::blank")]
    pub content: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub content_type: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub file_name: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    #[serde(skip_serializing_if = "compact::on")]
    pub enabled: bool,
}

impl Default for PartDoc {
    fn default() -> Self {
        Self {
            name: String::new(),
            kind: PartKind::Text,
            value: String::new(),
            files: vec![],
            content: String::new(),
            content_type: String::new(),
            file_name: String::new(),
            description: String::new(),
            enabled: true,
        }
    }
}

impl RequestDoc {
    /// Gives every example a new ID, for when this request is a copy of one that still exists.
    pub fn renew_examples(&mut self) {
        for example in &mut self.examples {
            example.id = new_id();
        }
    }

    /// Whether any example lacks an ID, or shares one with another example or with `taken`.
    pub(crate) fn has_unclear_examples(&self, taken: &HashSet<String>) -> bool {
        let mut seen = HashSet::new();
        self.examples.iter().any(|example| {
            example.id.is_empty() || taken.contains(&example.id) || !seen.insert(&example.id)
        })
    }

    /// Gives every example its own ID, not in `taken`. New IDs are derived from `place`, so every
    /// read produces the same ID.
    pub(crate) fn settle_examples(&mut self, taken: &HashSet<String>, place: &str) {
        let mut seen = HashSet::new();
        for (index, example) in self.examples.iter_mut().enumerate() {
            if example.id.is_empty() || taken.contains(&example.id) || seen.contains(&example.id) {
                example.id = id_from(&format!("{place}#{index}"));
            }
            seen.insert(example.id.clone());
        }
    }
}

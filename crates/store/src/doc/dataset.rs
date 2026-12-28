use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::compact;

/// Data that can be queried with SQL: sources are tables, views are saved questions.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct DatasetDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub sources: Vec<SourceDoc>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub views: Vec<ViewDoc>,
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
    #[default]
    File,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SourceDoc {
    pub id: String,
    /// Table name in SQL.
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    pub kind: SourceKind,
    /// Relative to the workspace folder; a file outside the workspace has its full path.
    #[serde(skip_serializing_if = "compact::blank")]
    pub path: String,
    #[serde(flatten)]
    #[ts(flatten)]
    pub read: ReadOptions,
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

/// How to read the file; only what differs from what the app guesses on its own is recorded.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(optional_fields)]
pub struct ReadOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub csv: Option<CsvOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub json: Option<JsonOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// Number of rows at the top of the sheet to skip before the column names.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skip: Option<u32>,
    /// Column types that override the guessed ones.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(as = "Option<BTreeMap<String, ColumnKind>>", optional)]
    pub columns: BTreeMap<String, ColumnKind>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(optional_fields)]
pub struct CsvOptions {
    /// One character, or `\t`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delimiter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
    /// `false` when the first row is already data.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(optional_fields)]
pub struct JsonOptions {
    /// JSONPath to the array holding the rows. Empty means the first array of objects found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ColumnKind {
    Text,
    Number,
    Boolean,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ViewDoc {
    pub id: String,
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    pub query: String,
    /// ID of the database source when this is that database's native SQL.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<String>,
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

impl DatasetDoc {
    /// Hand-written sources and views without an ID still have to be addressable, with the same ID
    /// every time they are opened.
    pub(crate) fn settle_ids(&mut self, place: &str) {
        let mut used = std::collections::HashSet::new();
        let sources = self
            .sources
            .iter_mut()
            .map(|part| ("source", &mut part.id, &part.name));
        let views = self
            .views
            .iter_mut()
            .map(|part| ("view", &mut part.id, &part.name));
        for (at, (kind, id, name)) in sources.chain(views).enumerate() {
            if id.trim().is_empty() || used.contains(id.as_str()) {
                *id = crate::id_from(&format!("{place}#{kind}/{name}/{at}"));
            }
            used.insert(id.clone());
        }
    }

    /// A source by ID or name, the name ignoring case.
    pub fn source(&self, wanted: &str) -> Option<&SourceDoc> {
        find(&self.sources, wanted, |part| (&part.id, &part.name))
    }

    pub fn view(&self, wanted: &str) -> Option<&ViewDoc> {
        find(&self.views, wanted, |part| (&part.id, &part.name))
    }

    /// Things addressed by name must not share one.
    pub fn name_clash(&self) -> Option<String> {
        let sources = self.sources.iter().map(|part| part.name.as_str());
        let views = self.views.iter().map(|part| part.name.as_str());
        twice(sources, "source")
            .or_else(|| twice(views.clone(), "view"))
            .or_else(|| {
                let same = |name: &&str| {
                    let lower = name.trim().to_lowercase();
                    let mut sources = self.sources.iter();
                    sources.any(|source| source.name.trim().to_lowercase() == lower)
                };
                let name = views.clone().find(same)?.trim();
                Some(format!(
                    "view {name} has the same name as a source; rename one of them"
                ))
            })
    }
}

fn twice<'a>(names: impl Iterator<Item = &'a str>, what: &str) -> Option<String> {
    let mut seen = std::collections::HashSet::new();
    for name in names {
        let name = name.trim();
        if name.is_empty() {
            return Some(format!("a {what} has no name yet"));
        }
        if !seen.insert(name.to_lowercase()) {
            return Some(format!("two {what}s are named {name}"));
        }
    }
    None
}

fn find<'a, T>(
    parts: &'a [T],
    wanted: &str,
    of: impl Fn(&T) -> (&String, &String),
) -> Option<&'a T> {
    let lower = wanted.to_lowercase();
    parts
        .iter()
        .find(|part| of(part).0 == wanted)
        .or_else(|| parts.iter().find(|part| of(part).1.to_lowercase() == lower))
}

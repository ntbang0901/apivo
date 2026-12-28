use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Field, text};
use crate::compact;

/// A group of frequently used headers that can be inserted into any request. Stored in
/// `s1post.yaml` so the team shares them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct HeaderPreset {
    #[serde(deserialize_with = "text")]
    pub id: String,
    #[serde(deserialize_with = "text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub headers: Vec<Field>,
}

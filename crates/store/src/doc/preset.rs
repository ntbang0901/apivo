use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Field, text};
use crate::compact;

/// Một nhóm header hay dùng, chèn được vào request bất kỳ. Nằm trong `s1post.yaml` để cả nhóm dùng chung.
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

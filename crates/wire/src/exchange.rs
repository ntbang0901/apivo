use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Asked, Content, Op, Outcome, Place, Question};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Push {
    /// Pack ID: sending the same ID again returns the same earlier answer.
    pub id: String,
    pub epoch: String,
    #[serde(default)]
    pub atomic: bool,
    #[serde(default)]
    pub ops: Vec<Op>,
    #[serde(default)]
    pub questions: Vec<Question>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Answer {
    /// The server's sequence number once the pack was taken.
    pub seq: i64,
    /// Permission mark at the time the pack was taken.
    pub view: String,
    pub ops: Vec<Outcome>,
    pub questions: Vec<Asked>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Pull {
    pub epoch: String,
    #[serde(default)]
    pub view: String,
    #[serde(default)]
    pub after: i64,
    #[serde(default)]
    pub limit: Option<u32>,
    /// Present while pulling again from the start: the server's number when that began.
    #[serde(default)]
    pub began: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Remote {
    pub id: String,
    pub kind: String,
    pub root: String,
    pub place: Place,
    pub content: Content,
    pub content_rev: i64,
    pub place_rev: i64,
    pub deleted: bool,
    pub seq: i64,
    /// Name of the last editor. Empty when the viewer may not know it.
    pub by: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct News {
    pub id: String,
    /// Empty means it can no longer be seen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<Remote>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Page {
    pub items: Vec<News>,
    pub questions: Vec<Question>,
    pub next: i64,
    pub more: bool,
}

/// The answer to [`At`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Recalled {
    pub items: Vec<News>,
}

/// Asks for items as they were when the server was at sequence number `seq`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct At {
    pub epoch: String,
    pub seq: i64,
    pub ids: Vec<String>,
}

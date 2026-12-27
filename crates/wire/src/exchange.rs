use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Asked, Content, Op, Outcome, Place, Question};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Push {
    /// Mã gói: gửi lại cùng mã thì nhận lại đúng câu trả lời cũ.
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
    /// Số thứ tự của server lúc nhận xong gói.
    pub seq: i64,
    /// Dấu quyền lúc nhận gói.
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
    /// Có khi đang kéo lại từ đầu: số của server lúc bắt đầu.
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
    /// Tên người sửa lần cuối. Trống khi người xem không được biết.
    pub by: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct News {
    pub id: String,
    /// Trống là không còn thấy được.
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

/// Câu trả lời cho [`At`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Recalled {
    pub items: Vec<News>,
}

/// Hỏi các phần tử như lúc server ở số thứ tự `seq`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct At {
    pub epoch: String,
    pub seq: i64,
    pub ids: Vec<String>,
}

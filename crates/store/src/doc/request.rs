use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{AuthDoc, CheckDoc, ExampleDoc, Field, LinkDoc, Scripts, SendSettings};
use crate::{
    compact,
    tree::{id_from, new_id},
};

/// Một HTTP request như người dùng soạn, còn nguyên `{{biến}}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RequestDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    /// Có thì nội dung ở đây đã được ghép từ bản gốc.
    #[serde(skip_serializing_if = "compact::none")]
    #[ts(optional = nullable)]
    pub link: Option<LinkDoc>,
    /// Markdown.
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub tags: Vec<String>,
    pub method: String,
    /// Không gồm phần sau dấu `?`: phần đó nằm ở `params`.
    #[serde(deserialize_with = "super::text")]
    pub url: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub params: Vec<Field>,
    /// Giá trị cho các đoạn `:ten` trong URL.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub path_params: Vec<Field>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub headers: Vec<Field>,
    /// `null` là lấy của folder hoặc collection chứa request.
    #[serde(skip_serializing_if = "compact::none")]
    pub auth: Option<AuthDoc>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub body: BodyDoc,
    /// Các body khác đã đặt tên, để đổi qua lại khi thử nhiều trường hợp.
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
    /// Khóa lạ trong file. Giữ lại để lưu từ app không xóa mất thứ người dùng tự ghi.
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
    /// Cả body là nội dung của một file.
    File,
    GraphQl,
}

/// Body của request. Chỉ phần ứng với `type` được gửi đi; các phần khác được giữ để người dùng
/// đổi kiểu qua lại mà không mất chữ đã gõ.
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
    /// Đường dẫn, tính từ thư mục của workspace nếu là đường dẫn tương đối.
    #[serde(skip_serializing_if = "compact::blank")]
    pub file: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub query: String,
    /// JSON người dùng gõ, có thể còn `{{biến}}`.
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

/// Một phần của body `multipart/form-data`.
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
    /// Nội dung file ở dạng base64, khi collection mang sẵn nội dung thay vì đường dẫn.
    /// Đã chọn file trên máy thì bỏ qua.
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
    /// Đặt ID mới cho mọi ví dụ, dùng khi request này là bản sao của một request vẫn còn đó.
    pub fn renew_examples(&mut self) {
        for example in &mut self.examples {
            example.id = new_id();
        }
    }

    /// Có ví dụ nào thiếu ID, trùng với ví dụ khác hay trùng với `taken` không.
    pub(crate) fn has_unclear_examples(&self, taken: &HashSet<String>) -> bool {
        let mut seen = HashSet::new();
        self.examples.iter().any(|example| {
            example.id.is_empty() || taken.contains(&example.id) || !seen.insert(&example.id)
        })
    }

    /// Mọi ví dụ có ID riêng, không trùng `taken`. ID mới suy ra từ `place`, để lần đọc nào cũng ra
    /// cùng một ID.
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

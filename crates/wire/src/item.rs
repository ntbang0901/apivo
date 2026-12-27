use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

/// Nội dung một phần tử: có "kind", không có "id", "order" và giá trị bí mật.
pub type Content = Map<String, Value>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Place {
    pub parent: Option<String>,
    pub order: i64,
}

/// Một thay đổi trên một phần tử.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Op {
    pub id: String,
    pub kind: String,
    /// Số mà máy khách đã thấy lần cuối, của riêng nội dung và của riêng chỗ đứng.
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
    /// Thấy được nhưng không được làm việc đó.
    Denied,
    /// ID này đã có ở chỗ người gửi không thấy.
    Taken,
    /// Gói đòi vào hết hoặc không vào gì, và có phần tử khác bị từ chối.
    Skipped,
    /// Gói này không bao giờ nhận được, xem [`fault`].
    Invalid,
}

/// Hai máy sửa cùng một chỗ: cả hai bản được giữ cho tới khi có người chọn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Question {
    pub id: String,
    pub item: String,
    pub fields: Vec<String>,
    pub mine: Content,
    pub theirs: Content,
    #[serde(default)]
    pub seq: i64,
    /// Gửi lên là đã trả lời; kéo về là người khác đã trả lời.
    #[serde(default)]
    pub settled: bool,
    /// Lúc trả lời, máy đó đang có nội dung số mấy của phần tử.
    #[serde(default)]
    pub on: i64,
}

/// Số phận của một câu hỏi (hay câu trả lời) đi trong gói.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Asked {
    Done,
    /// Người gửi không được sửa phần tử đó.
    Refused,
    /// Nội dung của phần tử trong cùng gói chưa vào được, nên câu hỏi cũng chưa vào.
    Later,
    /// Nội dung đã đổi từ lúc trả lời, nên câu hỏi vẫn mở.
    Open,
}

/// SHA-256 của JSON đã xếp khóa ở mọi cấp, để thứ tự khóa không làm hai nội dung thành khác nhau.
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

/// Có biến bí mật mang giá trị không. Giá trị chỉ được phép là một tham chiếu trọn vẹn vào két, giống
/// `Variable::vault_item` của app.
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

/// Vì sao thay đổi này không bao giờ nhận được, dù gửi lại lúc nào.
pub fn fault(op: &Op) -> Option<&'static str> {
    let parent = op.place.as_ref().and_then(|place| place.parent.as_deref());
    if !is_id(&op.id) || parent.is_some_and(|parent| !is_id(parent)) {
        return Some("ID chỉ gồm chữ không dấu, số, gạch và chấm, dài nhất 100 ký tự");
    }
    if !is_id(&op.kind) {
        return Some("loại phần tử không hợp lệ");
    }
    let content = op.content.as_ref()?;
    if content.get("kind").and_then(Value::as_str) != Some(op.kind.as_str()) {
        return Some("nội dung không ghi loại, hoặc loại không khớp");
    }
    if holds_secret(content) {
        return Some("biến bí mật không được mang giá trị");
    }
    None
}

#[cfg(test)]
mod tests;

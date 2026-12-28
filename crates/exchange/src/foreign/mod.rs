//! Phần chung khi đọc dữ liệu của app khác: dựng cây, đổi cách viết biến, giấu bí mật.

mod braces;
mod scoped;
mod secrets;
mod socket;
mod walk;

use std::sync::Arc;

use s1post_model::{ModelError, UrlDef};
use s1post_store::{
    AuthDoc, BodyKind, CollectionDoc, Doc, Field, FolderDoc, RequestDoc, Tree, VariableDoc, new_id,
};
use serde_json::Value;

use crate::{Bundle, Unreadable, looks_secret, text::decode};

pub(crate) use braces::rewrite;
pub(crate) use scoped::{clear_between_requests, folder_variables, prepend, set_before_send};
pub(crate) use secrets::{hide_secrets, mask_address};
pub(crate) use socket::{Sample, socket};
pub(crate) use walk::{each_doc, each_script, each_text};

/// Dấu nối các cấp trong `Note::place`.
pub(crate) const INSIDE: &str = " / ";

pub(crate) fn place(parent: &str, name: &str) -> String {
    match parent {
        "" => name.to_owned(),
        _ => format!("{parent}{INSIDE}{name}"),
    }
}

pub(crate) fn node(doc: Doc, children: Vec<Tree>) -> Tree {
    Tree {
        id: new_id(),
        doc: Arc::new(doc),
        children,
    }
}

pub(crate) fn collection(doc: CollectionDoc, children: Vec<Tree>) -> Tree {
    node(Doc::Collection(doc), children)
}

pub(crate) fn folder(doc: FolderDoc, children: Vec<Tree>) -> Tree {
    node(Doc::Folder(doc), children)
}

pub(crate) fn request(mut doc: RequestDoc) -> Tree {
    // Dòng trống trong cây thì người dùng không biết đó là gì.
    if doc.name.trim().is_empty() {
        "Chưa đặt tên".clone_into(&mut doc.name);
    }
    node(Doc::Request(Box::new(doc)), vec![])
}

/// Tách phần sau dấu `?` ra bảng tham số, giữ nguyên chữ như app cũ ghi.
pub(crate) fn split_url(url: &str) -> (String, Vec<Field>) {
    let mut def = UrlDef::parse(url.trim());
    let params = std::mem::take(&mut def.query);
    let fields = params.into_iter().map(|param| Field {
        name: param.key,
        value: param.value,
        enabled: !param.disabled,
        ..Field::default()
    });
    (def.text(), fields.collect())
}

/// Request với method, địa chỉ và tham số đã tách. Tham số app cũ ghi riêng đứng sau.
pub(crate) fn request_to(name: &str, method: &str, url: &str) -> RequestDoc {
    let (url, params) = split_url(url);
    let method = method.trim();
    RequestDoc {
        name: name.to_owned(),
        method: match method {
            "" => "GET".to_owned(),
            method => method.to_uppercase(),
        },
        url,
        params,
        ..RequestDoc::default()
    }
}

/// Các cặp `tên=giá trị` của body form đã mã hóa kiểu URL, giải mã ra chữ thường.
pub(crate) fn form_pairs(text: &str) -> Vec<Field> {
    let plain = |part: &str| {
        let spaced = part.replace('+', " ");
        let bytes: Vec<u8> = percent_encoding::percent_decode_str(&spaced).collect();
        decode(&bytes).into_owned()
    };
    text.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            Field::new(plain(name), plain(value))
        })
        .collect()
}

/// Biến thường, hoặc biến bí mật khi tên hay giá trị cho thấy vậy.
pub(crate) fn variable(name: &str, value: impl Into<Value>) -> VariableDoc {
    let value = value.into();
    VariableDoc {
        secret: looks_secret(name, value.as_str().unwrap_or_default()),
        ..VariableDoc::new(name, value)
    }
}

/// Thêm biến vào danh sách nếu chưa có tên đó.
pub(crate) fn add_variable(variables: &mut Vec<VariableDoc>, variable: VariableDoc) -> bool {
    let is_new = variables.iter().all(|known| known.name != variable.name);
    if is_new {
        variables.push(variable);
    }
    is_new
}

pub(crate) fn auth<const N: usize>(kind: &str, params: [(&str, String); N]) -> AuthDoc {
    let params = params
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| (name.to_owned(), Value::String(value)));
    AuthDoc {
        kind: kind.to_owned(),
        params: params.collect(),
    }
}

pub(crate) fn no_auth() -> Option<AuthDoc> {
    Some(auth("none", []))
}

/// Kiểu body ứng với một `Content-Type` của body dạng chữ.
pub(crate) fn text_kind(mime: &str) -> BodyKind {
    let mime = mime.split(';').next().unwrap_or_default().trim();
    let mime = mime.to_ascii_lowercase();
    if mime.ends_with("json") {
        BodyKind::Json
    } else if mime.ends_with("xml") {
        BodyKind::Xml
    } else if mime.ends_with("html") {
        BodyKind::Html
    } else if mime.ends_with("javascript") {
        BodyKind::JavaScript
    } else {
        BodyKind::Text
    }
}

/// Chữ của một ô: chuỗi giữ nguyên, số và cờ viết như JSON, còn lại là trống.
pub(crate) fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(_) | Value::Bool(_) => value.to_string(),
        _ => String::new(),
    }
}

pub(crate) fn field_of(value: &Value, key: &str) -> String {
    value.get(key).map(text_of).unwrap_or_default()
}

pub(crate) fn list_of<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

pub(crate) fn flag_of(value: &Value, key: &str) -> Option<bool> {
    value.get(key).and_then(Value::as_bool)
}

pub(crate) fn json(bytes: &[u8]) -> Result<Value, Unreadable> {
    serde_json::from_str(&decode(bytes)).map_err(|error| broken_json(&error))
}

pub(crate) fn broken_json(error: &serde_json::Error) -> Unreadable {
    Unreadable {
        message: "file không phải JSON hợp lệ, có thể nó bị cắt cụt hoặc sửa tay sai".into(),
        at: Some((error.line(), error.column())),
    }
}

impl From<ModelError> for Unreadable {
    fn from(error: ModelError) -> Self {
        match &error {
            ModelError::Json(error) => broken_json(error),
            ModelError::Shape(_) => Self::new(error.to_string()),
        }
    }
}

/// `{{$response('Tên #đầu-của-ID', đường dẫn, lúc gửi lại)}}`, viết như bộ chọn trong app. `None` khi
/// tên hay đường dẫn có ký tự không đặt được vào trong `{{ }}`.
pub(crate) fn response_ref(name: &str, id: &str, path: &str, resend: &str) -> Option<String> {
    let name: String = name.chars().filter(|c| !"{}\n\r".contains(*c)).collect();
    let short: String = id.chars().take(8).collect();
    let mut args = vec![
        format!("{name} #{short}"),
        path.to_owned(),
        resend.to_owned(),
    ];
    while args.len() > 1 && args.last().is_some_and(String::is_empty) {
        args.pop();
    }
    let quoted: Vec<String> = args.iter().map(|arg| quote(arg)).collect();
    let text = format!("$response({})", quoted.join(", "));
    (!text.contains(['{', '}', '\n'])).then(|| format!("{{{{{text}}}}}"))
}

/// Một chữ thành tham số có dấu nháy của hàm, như `quoteArgument` ở giao diện. Cũng là một chuỗi
/// JavaScript đúng, kể cả khi chữ dài nhiều dòng.
pub(crate) fn quote(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let escaped = text
        .replace('\\', "\\\\")
        .replace(quote, &format!("\\{quote}"))
        .replace('\n', "\\n")
        .replace('\r', "\\r");
    format!("{quote}{escaped}{quote}")
}

/// Nói mỗi điều một lần: một biến lạ dùng ở mười ô của một request chỉ cần một lời.
pub(crate) fn unique_notes(bundle: &mut Bundle) {
    let mut seen = std::collections::HashSet::new();
    bundle
        .notes
        .retain(|note| seen.insert((note.place.clone(), note.text.clone())));
}

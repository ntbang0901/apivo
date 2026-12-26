use std::path::Path;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use s1post_core::Body;
use s1post_model::{BodyDef, BodyMode, FileSource, GraphQl, Param};
use serde_json::Value;

use crate::{
    content_type::content_type,
    files::{FileAccess, FileError, decode_base64},
    multipart,
};

/// Body đã dựng xong cùng `Content-Type` cần thêm.
#[derive(Debug, Default)]
pub(crate) struct Payload {
    pub body: Body,
    pub content_type: Option<ContentType>,
    /// Những chỗ gửi được nhưng có lẽ không phải điều người dùng muốn.
    pub notes: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ContentType {
    pub value: String,
    pub place: Place,
}

/// Postman đặt `Content-Type` ở chỗ khác nhau tùy kiểu body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// Ngay sau header người dùng gõ, trước chữ ký.
    BeforeSignature,
    /// Sau chữ ký, trước các header tự thêm.
    AfterSignature,
    /// Sau mọi header tự thêm.
    Last,
    /// Sau cả `Content-Length`, chỉ có ở body là file.
    AfterLength,
}

impl Payload {
    /// `typed` là `Content-Type` người dùng đã tự gõ.
    pub fn build(
        def: &BodyDef,
        typed: Option<&str>,
        files: &FileAccess,
    ) -> Result<Self, FileError> {
        if def.disabled {
            return Ok(Self::default());
        }
        let mut notes = vec![];
        let built = match &def.mode {
            Some(BodyMode::Raw) => raw(def, typed),
            Some(BodyMode::GraphQl) => def.graphql.as_ref().map(|g| graphql(g, typed)),
            Some(BodyMode::UrlEncoded) => urlencoded(&def.urlencoded, typed),
            Some(BodyMode::FormData) => form(def, typed, files, &mut notes)?,
            Some(BodyMode::File) => file(def.file.as_ref(), typed, files, &mut notes)?,
            Some(BodyMode::Other(_)) | None => None,
        };
        Ok(Self {
            notes,
            ..built.unwrap_or_default()
        })
    }

    fn new(body: impl Into<Body>, value: Option<String>, place: Place) -> Self {
        Self {
            body: body.into(),
            content_type: value.map(|value| ContentType { value, place }),
            notes: vec![],
        }
    }
}

fn raw(def: &BodyDef, typed: Option<&str>) -> Option<Payload> {
    let text = def.raw.clone().filter(|text| !text.is_empty())?;
    let (value, place) = match def.language.as_deref() {
        Some("json") => ("application/json", Place::BeforeSignature),
        Some(language) => (language_type(language), Place::AfterSignature),
        None => ("text/plain", Place::AfterSignature),
    };
    let value = typed.is_none().then(|| value.to_owned());
    Some(Payload::new(text, value, place))
}

fn language_type(language: &str) -> &'static str {
    match language {
        "xml" => "application/xml",
        "html" => "text/html",
        "javascript" => "application/javascript",
        _ => "text/plain",
    }
}

fn graphql(graphql: &GraphQl, typed: Option<&str>) -> Payload {
    let mut fields = vec![format!("\"query\":{}", quote(&graphql.query))];
    if let Some(name) = graphql
        .operation_name
        .as_ref()
        .filter(|name| !name.is_empty())
    {
        fields.push(format!("\"operationName\":{}", quote(name)));
    }
    // Chèn nguyên văn: phần này có thể chứa số lớn hay định dạng mà đọc rồi ghi lại sẽ làm đổi.
    let variables = match &graphql.variables {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(other) => other.to_string(),
    };
    if !variables.is_empty() {
        fields.push(format!("\"variables\":{variables}"));
    }
    let value = typed.is_none().then(|| "application/json".to_owned());
    Payload::new(
        format!("{{{}}}", fields.join(",")),
        value,
        Place::AfterSignature,
    )
}

fn quote(text: &str) -> String {
    Value::from(text).to_string()
}

const FORM_URLENCODED: &str = "application/x-www-form-urlencoded";

fn urlencoded(params: &[Param], typed: Option<&str>) -> Option<Payload> {
    let pairs: Vec<_> = params
        .iter()
        .filter(|param| !param.disabled)
        .map(|param| {
            let value = param.value.as_deref().unwrap_or_default();
            format!("{}={}", encode(&param.key), encode(value))
        })
        .collect();
    if pairs.is_empty() {
        return None;
    }
    // Người dùng hay đổi kiểu body mà quên đổi header, nên kiểu không khớp thì thay.
    let keep = typed.is_some_and(|typed| starts_with(typed, FORM_URLENCODED));
    let value = (!keep).then(|| FORM_URLENCODED.to_owned());
    Some(Payload::new(pairs.join("&"), value, Place::Last))
}

const UNRESERVED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

fn encode(text: &str) -> String {
    utf8_percent_encode(text, UNRESERVED).to_string()
}

fn form(
    def: &BodyDef,
    typed: Option<&str>,
    files: &FileAccess,
    notes: &mut Vec<String>,
) -> Result<Option<Payload>, FileError> {
    if def.formdata.iter().all(|part| part.disabled) {
        return Ok(None);
    }
    let typed = typed.filter(|typed| starts_with(typed, "multipart/"));
    let own_boundary = typed.and_then(boundary_of);
    let boundary = own_boundary.clone().unwrap_or_else(new_boundary);
    let value = own_boundary.is_none().then(|| {
        let kind = typed.map_or("multipart/form-data".to_owned(), without_boundary);
        format!("{}; boundary={boundary}", kind.trim_end_matches([';', ' ']))
    });
    let body = multipart::build(&def.formdata, &boundary, files, notes)?;
    Ok(Some(Payload::new(body, value, Place::Last)))
}

fn boundary_of(content_type: &str) -> Option<String> {
    content_type
        .split(';')
        .find_map(boundary_param)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn boundary_param(param: &str) -> Option<&str> {
    let (name, value) = param.split_once('=')?;
    let is_boundary = name.trim().eq_ignore_ascii_case("boundary");
    is_boundary.then(|| value.trim().trim_matches('"'))
}

/// `boundary=` để trống phải bỏ hẳn, vì nhiều server chỉ đọc tham số đầu tiên.
fn without_boundary(content_type: &str) -> String {
    let params = content_type.split(';');
    let kept: Vec<_> = params
        .filter(|param| boundary_param(param).is_none())
        .collect();
    kept.join(";")
}

fn new_boundary() -> String {
    format!("----s1post-{}", crate::random::text(24))
}

fn file(
    source: Option<&FileSource>,
    typed: Option<&str>,
    files: &FileAccess,
    notes: &mut Vec<String>,
) -> Result<Option<Payload>, FileError> {
    let path = match source {
        Some(FileSource::Path(path)) if !path.is_empty() => path,
        Some(FileSource::Path(_)) | None => {
            notes.push("body là file nhưng chưa chọn file, nên body trống".to_owned());
            return Ok(None);
        }
        Some(FileSource::Content(text)) => {
            let bytes = decode_base64(text).unwrap_or_else(|| {
                let note = "nội dung của body file không phải base64 nên được gửi nguyên chữ";
                notes.push(note.to_owned());
                text.clone().into_bytes()
            });
            return Ok(Some(Payload::new(bytes, None, Place::Last)));
        }
    };
    let mut body = Body::empty();
    body.push_file(files.resolve(path)?)
        .map_err(|source| FileError::Unreadable {
            path: path.clone(),
            source,
        })?;
    let value = typed.is_none().then(|| content_type(Path::new(path)));
    Ok(Some(Payload::new(body, value, Place::AfterLength)))
}

fn starts_with(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

#[cfg(test)]
mod tests;

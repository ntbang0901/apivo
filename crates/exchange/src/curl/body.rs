use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use s1post_store::{BodyDoc, BodyKind, Field};

use super::multipart;

/// Một mẩu dữ liệu từ các cờ `--data…`.
#[derive(Debug)]
pub(super) enum Piece {
    Raw(String),
    /// Từ `--data-urlencode`: `value` chưa mã hóa.
    Plain {
        name: Option<String>,
        value: String,
    },
    /// Từ `--json`: nối thẳng vào phần trước, không có dấu `&`.
    Json(String),
    File(String),
}

pub(super) const FORM: &str = "application/x-www-form-urlencoded";

/// Phải làm gì với header `Content-Type` để request gửi đi đúng như curl.
#[derive(Debug, PartialEq)]
pub(super) enum TypeHeader {
    Keep,
    /// App tự thêm đúng giá trị này theo kiểu body.
    Drop,
    Add(&'static str),
}

/// `typed` là `Content-Type` ghi trong lệnh; `hidden` là lệnh yêu cầu không gửi header đó.
pub(super) fn from_data(
    pieces: &[Piece],
    typed: Option<&str>,
    hidden: bool,
    notes: &mut Vec<String>,
) -> (BodyDoc, TypeHeader) {
    if let [Piece::File(path)] = pieces {
        let body = BodyDoc {
            kind: BodyKind::File,
            file: path.clone(),
            ..BodyDoc::default()
        };
        return (body, default_type(typed, hidden));
    }
    for piece in pieces {
        if let Piece::File(path) = piece {
            notes.push(format!(
                "chưa ghép được nội dung file {path} với phần dữ liệu còn lại; hãy tự thêm vào body"
            ));
        }
    }
    let text = joined(pieces);
    if text.is_empty() {
        return (BodyDoc::default(), default_type(typed, hidden));
    }
    let raw = |kind| BodyDoc {
        kind,
        text: text.clone(),
        ..BodyDoc::default()
    };
    let guessed = if looks_like_json(&text) {
        BodyKind::Json
    } else {
        BodyKind::Text
    };
    let form = || {
        let fields = fields(pieces).filter(|_| guessed == BodyKind::Text)?;
        Some(BodyDoc {
            kind: BodyKind::Form,
            form: fields,
            ..BodyDoc::default()
        })
    };
    let Some(typed) = typed else {
        if let Some(form) = form() {
            return (form, TypeHeader::Drop);
        }
        if guessed == BodyKind::Json && !hidden {
            notes.push(format!(
                "lệnh không ghi Content-Type nên curl gửi JSON này với kiểu {FORM}; \
                 nếu server cần JSON thì xóa header Content-Type"
            ));
        }
        return (raw(guessed), default_type(None, hidden));
    };
    let essence = typed
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    // Có thêm `charset` hay phần khác thì phải giữ header người dùng ghi.
    let keep_unless = |usual: &str| match typed.trim().eq_ignore_ascii_case(usual) {
        true => TypeHeader::Drop,
        false => TypeHeader::Keep,
    };
    match essence.as_str() {
        FORM => match form() {
            Some(form) => (form, keep_unless(FORM)),
            None => (raw(guessed), TypeHeader::Keep),
        },
        "multipart/form-data" => match multipart::read(&text, typed, notes) {
            Some(body) => (body, TypeHeader::Drop),
            None => (raw(BodyKind::Text), TypeHeader::Keep),
        },
        "text/html" => (raw(BodyKind::Html), keep_unless("text/html")),
        "text/plain" => (raw(BodyKind::Text), keep_unless("text/plain")),
        kind if kind.ends_with("json") => (raw(BodyKind::Json), keep_unless("application/json")),
        kind if kind.ends_with("xml") => (raw(BodyKind::Xml), keep_unless("application/xml")),
        kind if kind.ends_with("javascript") => (
            raw(BodyKind::JavaScript),
            keep_unless("application/javascript"),
        ),
        _ => (raw(guessed), TypeHeader::Keep),
    }
}

fn default_type(typed: Option<&str>, hidden: bool) -> TypeHeader {
    if typed.is_some() || hidden {
        TypeHeader::Keep
    } else {
        TypeHeader::Add(FORM)
    }
}

/// Dữ liệu như curl sẽ gửi.
fn joined(pieces: &[Piece]) -> String {
    let mut text = String::new();
    for piece in pieces {
        if !text.is_empty() && !matches!(piece, Piece::Json(_) | Piece::File(_)) {
            text.push('&');
        }
        match piece {
            Piece::Raw(raw) | Piece::Json(raw) => text += raw,
            Piece::Plain { name, value } => {
                let value = utf8_percent_encode(value, UNRESERVED).to_string();
                text += &named(name.as_deref(), &value.replace("%20", "+"));
            }
            Piece::File(_) => {}
        }
    }
    text
}

const UNRESERVED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// Chỉ mã hóa những dấu làm URL bị hiểu khác đi. Phần còn lại app tự mã hóa lúc gửi, nên người dùng
/// vẫn đọc được chữ có dấu trong bảng param.
fn readable(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if "%+&#=".contains(c) || c.is_control() {
            out += &format!("%{:02X}", c as u32);
        } else {
            out.push(c);
        }
    }
    out
}

/// Dữ liệu khi nó nằm sau dấu `?`.
pub(super) fn as_query(pieces: &[Piece]) -> String {
    let texts = pieces.iter().filter_map(|piece| match piece {
        Piece::Raw(raw) | Piece::Json(raw) => Some(raw.clone()),
        Piece::Plain { name, value } => Some(named(name.as_deref(), &readable(value))),
        Piece::File(_) => None,
    });
    texts
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("&")
}

fn named(name: Option<&str>, value: &str) -> String {
    match name {
        Some(name) => format!("{name}={value}"),
        None => value.to_owned(),
    }
}

/// `None` khi có chỗ không phải là cặp `tên=giá trị`, lúc đó phải gửi nguyên văn.
fn fields(pieces: &[Piece]) -> Option<Vec<Field>> {
    let mut fields = vec![];
    for piece in pieces {
        match piece {
            Piece::Raw(raw) => {
                // XML hay `cpu,host=a value=1` cũng có dấu bằng, nhưng mã hóa lại thì server không đọc được.
                let is_odd = |c: char| c.is_whitespace() || "<>\"',;".contains(c);
                if raw.contains(char::is_control) {
                    return None;
                }
                for pair in raw.split('&') {
                    let (name, value) = pair.split_once('=')?;
                    if name.contains(is_odd) {
                        return None;
                    }
                    let name = decoded(name).filter(|name| !name.is_empty())?;
                    fields.push(Field::new(name, decoded(value)?));
                }
            }
            Piece::Plain {
                name: Some(name),
                value,
            } => fields.push(Field::new(decoded(name)?, value)),
            Piece::Plain { name: None, .. } | Piece::Json(_) | Piece::File(_) => return None,
        }
    }
    Some(fields)
}

fn decoded(text: &str) -> Option<String> {
    let text = text.replace('+', " ");
    let decoded = percent_decode_str(&text).decode_utf8().ok()?.into_owned();
    Some(decoded)
}

fn looks_like_json(text: &str) -> bool {
    let text = text.trim();
    let is_object = text.starts_with('{') && !text.starts_with("{{") && text.ends_with('}');
    is_object || text.starts_with('[') && text.ends_with(']')
}

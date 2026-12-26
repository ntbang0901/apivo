//! Mật khẩu và token viết thẳng trong header, body và script của file cũ.

use std::sync::Arc;

use s1post_store::{BodyKind, Doc, RequestDoc, Tree};
use serde_json::Value;

use super::variables::Variables;
use crate::{DataFile, looks_secret};

/// Header xác thực: giữ lại cách gửi (`Bearer`, `Basic`), chỉ giấu phần bí mật.
pub fn hide_header(variables: &mut Variables, name: &str, value: &str) -> String {
    if value.contains("{{") {
        return value.to_owned();
    }
    let is_credential = ["authorization", "proxy-authorization"]
        .iter()
        .any(|one| name.eq_ignore_ascii_case(one));
    if is_credential {
        let (scheme, secret) = value.split_once(' ').unwrap_or(("", value));
        if secret.trim().is_empty() {
            return value.to_owned();
        }
        let variable = match scheme.to_ascii_lowercase().as_str() {
            "basic" => "basic_auth",
            _ => "token",
        };
        let variable = variables.secret(variable, secret.trim());
        return format!("{scheme} {{{{{variable}}}}}")
            .trim_start()
            .to_owned();
    }
    // Cookie mang phiên đăng nhập.
    if name.eq_ignore_ascii_case("cookie") {
        let variable = variables.secret("cookie", value);
        return format!("{{{{{variable}}}}}");
    }
    variables.hide(name, value)
}

/// Body JSON, form hay XML: giá trị của những khóa như `password` thành biến.
pub fn hide_body(variables: &mut Variables, request: &mut RequestDoc) {
    let body = &mut request.body;
    match body.kind {
        BodyKind::Form => {
            for field in &mut body.form {
                let value = field.value.take();
                field.value = value.map(|value| variables.hide(&field.name, &value));
            }
        }
        BodyKind::Multipart => {
            for part in &mut body.parts {
                part.value = variables.hide(&part.name, &part.value);
            }
        }
        BodyKind::Json => hide_json(variables, &mut body.text),
        BodyKind::Xml | BodyKind::Text | BodyKind::Html => {
            if body.text.trim_start().starts_with('<') {
                hide_xml(variables, &mut body.text);
            } else {
                hide_json(variables, &mut body.text);
            }
        }
        _ => {}
    }
}

/// Sửa thẳng trong chữ để giữ nguyên cách viết của người dùng.
fn hide_json(variables: &mut Variables, text: &mut String) {
    fn collect(value: &Value, found: &mut Vec<(String, String)>) {
        match value {
            Value::Object(map) => {
                for (key, value) in map {
                    match value {
                        Value::String(text) => found.push((key.clone(), text.clone())),
                        value => collect(value, found),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| collect(item, found)),
            _ => {}
        }
    }
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return;
    };
    let mut found = vec![];
    collect(&value, &mut found);
    for (key, value) in found {
        let hidden = variables.hide(&key, &value);
        if hidden != value {
            let written = Value::String(value).to_string();
            *text = text.replace(&written, &Value::String(hidden).to_string());
        }
    }
}

/// Chữ nằm ngay trong những thẻ như `<wsse:Password>`.
pub fn hide_xml(variables: &mut Variables, text: &mut String) {
    let mut from = 0;
    while let Some(open) = text[from..].find('<').map(|at| from + at) {
        let Some(close) = text[open..].find('>').map(|at| open + at) else {
            break;
        };
        from = close + 1;
        let tag = &text[open + 1..close];
        if tag.starts_with(['/', '!', '?']) || tag.ends_with('/') {
            continue;
        }
        let tag = tag.split_whitespace().next().unwrap_or_default();
        let name = tag.rsplit(':').next().unwrap_or_default();
        let Some(end) = text[from..].find('<').map(|at| from + at) else {
            break;
        };
        let value = text[from..end].to_owned();
        let closes = text[end..].starts_with("</");
        if !closes || value.trim().is_empty() || !looks_secret(name, "") {
            continue;
        }
        let plain = quick_xml::escape::unescape(&value).map_or(value.clone(), |plain| plain.into());
        let hidden = variables.hide(name, &plain);
        if hidden != plain {
            text.replace_range(from..end, &hidden);
            from += hidden.len();
        }
    }
}

/// Giá trị đủ riêng để thay ở mọi nơi mà không đụng nhầm chữ thường.
fn is_distinct(value: &str) -> bool {
    value.len() >= 6 && !value.chars().all(|letter| letter.is_ascii_lowercase())
}

/// Bí mật còn chép nguyên ở chỗ khác, như trong script hay mô tả, cũng thành tên biến.
pub fn sweep(tree: &mut Tree, files: &mut [DataFile], variables: &Variables) {
    let secrets: Vec<(&str, String)> = variables
        .secrets
        .iter()
        .filter(|(value, _)| is_distinct(value))
        .map(|(value, name)| (value.as_str(), format!("{{{{{name}}}}}")))
        .collect();
    if secrets.is_empty() {
        return;
    }
    sweep_tree(tree, &secrets);
    for file in files {
        for (secret, name) in &secrets {
            file.text = file.text.replace(secret, name);
        }
    }
}

fn sweep_tree(tree: &mut Tree, secrets: &[(&str, String)]) {
    let cleaned = match tree.doc.as_ref() {
        Doc::Request(doc) => scrub(&**doc, secrets).map(|doc| Doc::Request(Box::new(doc))),
        Doc::Folder(doc) => scrub(doc, secrets).map(Doc::Folder),
        Doc::Collection(doc) => scrub(doc, secrets).map(Doc::Collection),
        Doc::Environment(_) => None,
    };
    if let Some(doc) = cleaned {
        tree.doc = Arc::new(doc);
    }
    for child in &mut tree.children {
        sweep_tree(child, secrets);
    }
}

/// `None` khi không có gì phải thay. `variables` là nơi giữ chính giá trị bí mật nên để nguyên.
fn scrub<T: serde::Serialize + serde::de::DeserializeOwned>(
    doc: &T,
    secrets: &[(&str, String)],
) -> Option<T> {
    fn walk(value: &mut Value, secrets: &[(&str, String)], changed: &mut bool) {
        match value {
            Value::String(text) => {
                for (secret, name) in secrets {
                    if text.contains(secret) {
                        *text = text.replace(secret, name);
                        *changed = true;
                    }
                }
            }
            Value::Array(items) => {
                for item in items {
                    walk(item, secrets, changed);
                }
            }
            Value::Object(map) => {
                for (key, value) in map {
                    if key != "variables" {
                        walk(value, secrets, changed);
                    }
                }
            }
            _ => {}
        }
    }
    let mut value = serde_json::to_value(doc).ok()?;
    let mut changed = false;
    walk(&mut value, secrets, &mut changed);
    if !changed {
        return None;
    }
    serde_json::from_value(value).ok()
}

#[cfg(test)]
mod tests {
    use s1post_store::BodyDoc;

    use super::*;

    fn hidden(kind: BodyKind, text: &str) -> (String, usize) {
        let mut variables = Variables::default();
        let mut request = RequestDoc {
            body: BodyDoc {
                kind,
                text: text.into(),
                ..BodyDoc::default()
            },
            ..RequestDoc::default()
        };
        hide_body(&mut variables, &mut request);
        (request.body.text, variables.list.len())
    }

    #[test]
    fn passwords_inside_bodies_become_variables() {
        let (text, count) = hidden(
            BodyKind::Json,
            "{ \"user\": \"an\", \"a\": [{\"password\": \"Mật\\\"1\"}] }",
        );
        assert_eq!(
            (text.as_str(), count),
            (
                "{ \"user\": \"an\", \"a\": [{\"password\": \"{{password}}\"}] }",
                1
            )
        );
        let (text, count) = hidden(
            BodyKind::Xml,
            "<a><wsse:Password Type=\"x\">p&amp;1</wsse:Password><Password/><token>{{t}}</token><b>p&amp;1</b></a>",
        );
        assert_eq!(
            text,
            "<a><wsse:Password Type=\"x\">{{Password}}</wsse:Password><Password/><token>{{t}}</token><b>p&amp;1</b></a>"
        );
        assert_eq!(count, 1);
    }

    #[test]
    fn credentials_in_headers_keep_their_scheme() {
        let mut variables = Variables::default();
        let value = hide_header(&mut variables, "Authorization", "Bearer abc.def");
        assert_eq!(value, "Bearer {{token}}");
        let value = hide_header(&mut variables, "authorization", "Basic YW46MQ==");
        assert_eq!(value, "Basic {{basic_auth}}");
        assert_eq!(
            hide_header(&mut variables, "Accept", "text/xml"),
            "text/xml"
        );
        assert_eq!(
            hide_header(&mut variables, "X-Api-Key", "k1"),
            "{{X-Api-Key}}"
        );
    }
}

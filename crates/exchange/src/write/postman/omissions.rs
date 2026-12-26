//! Những gì của s1post mà file của Postman không chứa được.

use s1post_core::Auth;
use s1post_oauth::missing_in_postman;
use s1post_store::{AuthDoc, Doc, EnvironmentDoc, GLOBALS, RequestDoc, Tree, VariableDoc};
use serde_json::{Map, Value};

use super::adapt::vault_names;
use crate::{
    own_syntax,
    write::{Environment, Omission, attached},
};

pub(super) fn of_tree(tree: &Tree, found: &mut Vec<Omission>) {
    tree.visit(&mut |one| {
        for text in of_doc(&one.doc) {
            found.push(Omission {
                item: one.id.clone(),
                text,
            });
        }
    });
}

pub(super) fn of_environment(
    environment: &Environment,
    base: Option<&str>,
    found: &mut Vec<Omission>,
) {
    let doc = &environment.doc;
    let mut texts = vec![];
    if let Some(base) = base {
        texts.push(format!(
            "lấy biến từ “{base}”: file đã gộp đủ biến, nhưng sau này sửa “{base}” thì không đổi theo"
        ));
    }
    if doc.careful || doc.confirm_changes || !doc.color.is_empty() {
        texts.push("màu và đánh dấu môi trường thật không đi theo".into());
    }
    if !doc.description.is_empty() {
        texts.push("mô tả của môi trường không đi theo".into());
    }
    texts.extend(of_scope(doc));
    found.extend(texts.into_iter().map(|text| Omission {
        item: environment.id.clone(),
        text,
    }));
}

pub(super) fn of_globals(doc: &EnvironmentDoc, found: &mut Vec<Omission>) {
    found.extend(of_scope(doc).into_iter().map(|text| Omission {
        item: GLOBALS.to_owned(),
        text,
    }));
}

/// Những gì nằm trong biến của một môi trường hay biến toàn cục.
fn of_scope(doc: &EnvironmentDoc) -> Vec<String> {
    let value = serde_json::to_value(doc).unwrap_or_default();
    let mut texts = vec![];
    texts.extend(syntax_note(&value));
    texts.extend(pointer_note(&doc.variables));
    texts.extend(vault_note(&value));
    texts.extend(unknown_keys(&doc.extra));
    texts
}

/// Biến bí mật trỏ vào két giữ nguyên tên và để trống, khác với `{{vault:…}}` viết giữa chữ.
fn pointer_note(variables: &[VariableDoc]) -> Option<String> {
    let pointers: Vec<String> = variables
        .iter()
        .filter(|variable| variable.secret)
        .filter_map(|variable| {
            let item = variable.vault_item()?;
            Some(format!("{} (mục “{item}”)", variable.name))
        })
        .collect();
    (!pointers.is_empty()).then(|| {
        format!(
            "biến trỏ vào két của s1post được để trống, hãy điền giá trị: {}",
            pointers.join(", ")
        )
    })
}

fn of_doc(doc: &Doc) -> Vec<String> {
    let mut texts = vec![];
    let (headers, tags, auth, extra) = match doc {
        Doc::Collection(doc) => {
            if !doc.status.is_empty() {
                texts.push(format!("trạng thái “{}” không đi theo", doc.status));
            }
            if !doc.runs.is_empty() {
                let names: Vec<&str> = doc.runs.iter().map(|run| run.name.as_str()).collect();
                texts.push(format!(
                    "cách chạy đã lưu không đi theo: {}",
                    names.join(", ")
                ));
            }
            if !doc.environments.is_empty() {
                texts.push(
                    "danh sách môi trường đi kèm không đi theo, sang app kia phải tự chọn môi trường"
                        .into(),
                );
            }
            (&doc.headers[..], &doc.tags, &doc.auth, &doc.extra)
        }
        Doc::Folder(doc) => (&doc.headers[..], &doc.tags, &doc.auth, &doc.extra),
        Doc::Request(doc) => {
            of_request(doc, &mut texts);
            (&[][..], &doc.tags, &doc.auth, &doc.extra)
        }
        Doc::Environment(_) => return texts,
    };
    if !headers.is_empty() {
        texts.push(
            "header đặt chung ở đây được ghi thẳng vào từng request bên trong, vì Postman không có \
             chỗ đặt chung"
                .into(),
        );
    }
    if !tags.is_empty() {
        texts.push(format!("nhãn không đi theo: {}", tags.join(", ")));
    }
    texts.extend(auth.as_ref().and_then(auth_note));
    let value = serde_json::to_value(doc).unwrap_or_default();
    texts.extend(syntax_note(&value));
    if let Doc::Collection(doc) = doc {
        texts.extend(pointer_note(&doc.variables));
    }
    texts.extend(vault_note(&value));
    texts.extend(unknown_keys(extra));
    texts
}

fn of_request(doc: &RequestDoc, texts: &mut Vec<String>) {
    if doc.link.is_some() {
        texts.push("liên kết với request gốc không đi theo, file chứa bản đầy đủ".into());
    }
    if !doc.saved_bodies.is_empty() {
        texts.push(format!(
            "chỉ body đang chọn được xuất, {} body đã lưu khác không đi theo",
            doc.saved_bodies.len()
        ));
    }
    if doc.examples.iter().any(|example| example.baseline) {
        texts.push("Postman không có mốc so sánh, ví dụ làm mốc thành ví dụ thường".into());
    }
    for path in attached(&doc.body) {
        texts.push(format!(
            "file đính kèm chỉ ghi đường dẫn “{path}”, nội dung không nằm trong file xuất"
        ));
    }
}

fn auth_note(auth: &AuthDoc) -> Option<String> {
    let auth = Auth {
        kind: auth.kind.clone(),
        params: auth.params.clone(),
    };
    let why = missing_in_postman(&auth)?;
    Some(match auth.kind.as_str() {
        "loginRequest" => format!("{why}. File ghi là không xác thực"),
        _ => why.to_owned(),
    })
}

fn syntax_note(doc: &Value) -> Option<String> {
    let found: Vec<String> = own_syntax(doc)
        .iter()
        .filter(|name| !name.starts_with("vault:"))
        .map(|name| format!("{{{{{name}}}}}"))
        .collect();
    (!found.is_empty()).then(|| {
        format!(
            "chỉ s1post hiểu {}, app khác gửi đi nguyên chữ",
            found.join(", ")
        )
    })
}

fn vault_note(doc: &Value) -> Option<String> {
    let mut doc = doc.clone();
    if let Some(variables) = doc.get_mut("variables").and_then(Value::as_array_mut) {
        variables.retain(|variable| variable.get("secret") != Some(&Value::Bool(true)));
    }
    let names: Vec<String> = vault_names(&doc).into_iter().collect();
    (!names.is_empty()).then(|| {
        format!(
            "Postman không đọc được két của s1post: {} thành biến bí mật để trống, tên bắt đầu bằng \
             “vault-”, hãy điền giá trị",
            names.join(", ")
        )
    })
}

/// Khóa người dùng tự ghi vào file YAML. `postman` giữ phần đọc được từ Postman và được ghi lại.
fn unknown_keys(extra: &Map<String, Value>) -> Option<String> {
    let keys: Vec<&str> = extra
        .keys()
        .filter(|key| *key != "postman")
        .map(String::as_str)
        .collect();
    (!keys.is_empty()).then(|| format!("khóa tự ghi trong file không đi theo: {}", keys.join(", ")))
}

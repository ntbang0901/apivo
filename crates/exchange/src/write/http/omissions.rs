//! Những gì một file `.http` không làm được.

use s1post_store::{Doc, EnvironmentDoc, RequestDoc, Scripts, Tree};
use serde_json::Value;

use crate::{
    own_syntax,
    write::{Omission, attached},
};

/// Kiểu xác thực viết được thành header mà ít nhất một trình đọc hiểu.
const WRITTEN: [&str; 7] = [
    "none", "bearer", "basic", "digest", "apikey", "awsv4", "oauth2",
];
/// Biến có sẵn mà trình đọc `.http` cũng có.
const SHARED: [&str; 3] = ["$timestamp", "$randomInt", "$uuid"];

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

fn of_doc(doc: &Doc) -> Vec<String> {
    let mut texts = vec![];
    let (auth, scripts) = match doc {
        Doc::Collection(doc) => (&doc.auth, &doc.scripts),
        Doc::Folder(doc) => (&doc.auth, &doc.scripts),
        Doc::Request(doc) => {
            of_request(doc, &mut texts);
            (&doc.auth, &doc.scripts)
        }
        Doc::Environment(_) => return texts,
    };
    if let Some(auth) = auth {
        let kind = auth.kind.as_str();
        let token = auth.params.get("accessToken").and_then(Value::as_str);
        if !WRITTEN.contains(&kind) || kind == "oauth2" && token.is_none_or(str::is_empty) {
            texts.push(format!(
                "kiểu xác thực “{kind}” không viết được vào file .http, request được ghi không kèm nó"
            ));
        } else if kind == "awsv4" {
            texts.push("chỉ REST Client của VS Code ký được xác thực AWS".into());
        }
    }
    if *scripts != Scripts::default() {
        texts.push(
            match doc {
                Doc::Request(_) => {
                    "script không chạy được trong file .http, chỉ được ghi thành chú thích"
                }
                _ => "script chung ở đây không đi theo vào file .http",
            }
            .into(),
        );
    }
    texts.extend(strange_note(&serde_json::to_value(doc).unwrap_or_default()));
    texts
}

/// Môi trường và biến toàn cục đi vào file env, nên cũng có thể chứa thứ trình đọc không hiểu.
pub(super) fn of_scope(item: &str, doc: &EnvironmentDoc, found: &mut Vec<Omission>) {
    let value = serde_json::to_value(doc).unwrap_or_default();
    found.extend(strange_note(&value).map(|text| Omission {
        item: item.to_owned(),
        text,
    }));
}

fn strange_note(value: &Value) -> Option<String> {
    let mut strange: Vec<String> = own_syntax(value)
        .iter()
        .map(|name| format!("{{{{{name}}}}}"))
        .collect();
    let text = value.to_string();
    // Mục trong két và biến có sẵn không phải biểu thức nên `own_syntax` không kể ra.
    let ours = s1post_model::variable_names(&text)
        .filter(|name| {
            name.starts_with("vault:") || name.starts_with('$') && !SHARED.contains(name)
        })
        .map(|name| format!("{{{{{name}}}}}"));
    strange.extend(ours);
    strange.sort_unstable();
    strange.dedup();
    (!strange.is_empty()).then(|| {
        format!(
            "trình đọc file .http có thể không hiểu {}",
            strange.join(", ")
        )
    })
}

fn of_request(doc: &RequestDoc, texts: &mut Vec<String>) {
    if doc.link.is_some() {
        texts.push("liên kết với request gốc không đi theo, file chứa bản đầy đủ".into());
    }
    if !doc.examples.is_empty() {
        texts.push("ví dụ đã lưu không đi theo vào file .http".into());
    }
    if !doc.saved_bodies.is_empty() {
        texts.push(format!(
            "chỉ body đang chọn được xuất, {} body đã lưu khác không đi theo",
            doc.saved_bodies.len()
        ));
    }
    for path in attached(&doc.body) {
        texts.push(format!(
            "file đính kèm chỉ ghi đường dẫn “{path}”, nội dung không nằm trong file xuất"
        ));
    }
    let is_mark = |line: &str| {
        ["###", "< ", "> "]
            .iter()
            .any(|mark| line.starts_with(mark))
    };
    if doc.body.text.lines().any(is_mark) {
        texts.push(
            "body có dòng mở đầu bằng ###, “< ” hoặc “> ”, trình đọc file .http sẽ hiểu khác"
                .into(),
        );
    }
}

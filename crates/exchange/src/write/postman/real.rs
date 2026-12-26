//! Đọc collection thật, xuất ra, đọc lại: hai lần đọc phải ra cùng một cây, và xuất lại lần nữa phải
//! ra đúng những byte ấy.

use std::collections::BTreeMap;

use s1post_store::{Doc, Tree};
use serde_json::Value;

use super::Collections;
use crate::{
    Chosen,
    testing::{format_of, read},
    write::{Export, OutFile, Writer},
};

/// Chạy với `S1POST_REAL_COLLECTIONS=<thư mục>`, mỗi collection nằm ở `<thư mục>/*/collection.json`.
/// Thêm `S1POST_EXPORT_OUT=<thư mục>` thì file xuất được giữ lại để soát bằng công cụ khác.
#[test]
fn real_collections_come_back_the_same_after_export() {
    let Ok(folder) = std::env::var("S1POST_REAL_COLLECTIONS") else {
        return;
    };
    let kept = std::env::var("S1POST_EXPORT_OUT").ok();
    let mut count = 0;
    let mut wrong = BTreeMap::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let folder = entry.unwrap().path();
        let Ok(bytes) = std::fs::read(folder.join("collection.json")) else {
            continue;
        };
        // Thư mục tải về còn lẫn vài file không phải collection.
        if format_of("collection.json", &bytes).is_none() {
            continue;
        }
        let Ok(first) = read("collection.json", &bytes) else {
            continue;
        };
        count += 1;
        let written = export(&first.collections);
        let name = folder.file_name().unwrap().to_string_lossy().into_owned();
        if let Some(kept) = &kept {
            std::fs::write(format!("{kept}/{name}.json"), &written[0].bytes).unwrap();
        }
        let second = match read(&written[0].path, &written[0].bytes) {
            Ok(second) => second,
            Err(error) => {
                wrong.insert(name, format!("không đọc lại được: {error}"));
                continue;
            }
        };
        if let Some(difference) = difference(&first.collections[0], &second.collections[0]) {
            wrong.insert(name, difference);
        } else if export(&second.collections) != written {
            wrong.insert(name, "xuất lần hai ra file khác".to_owned());
        }
    }
    println!("đã xuất {count} collection");
    assert!(count > 0);
    assert!(
        wrong.is_empty(),
        "{} collection khác: {wrong:#?}",
        wrong.len()
    );
}

fn export(collections: &[Tree]) -> Vec<OutFile> {
    let export = Export {
        collections: collections.to_vec(),
        ..Export::default()
    };
    let none = serde_json::Map::new();
    let options = Chosen::new(Collections.options(), &none);
    Collections.write(&export, &options).unwrap().files
}

/// Hai chỗ đổi có chủ ý: `{{vault:…}}` thành biến thường vì Postman không đọc được két của s1post,
/// và URL viết thừa một dấu `/` sau giao thức được viết lại cho đúng.
fn expected(doc: &Doc) -> Value {
    let mut value = serde_json::to_value(doc).unwrap();
    settle(&mut value, true);
    // Rác mà schema không nhận thì không được ghi lại, chỗ chứa nó còn rỗng.
    if let Some(Value::Object(kept)) = value.get_mut("postman") {
        kept.retain(|key, value| match key.as_str() {
            "info" => value
                .as_object()
                .is_some_and(|info| info.values().any(|one| !one.is_null())),
            "protocolProfileBehavior" => value.is_object(),
            _ => !value.is_null(),
        });
        // Xác thực kèm mấy kiểu để `null` được giữ nguyên ở đây, ghi ra rồi thì không cần nữa.
        if let Some(Value::Object(request)) = kept.get_mut("request") {
            request.remove("auth");
        }
        if kept.is_empty() {
            value.as_object_mut().unwrap().remove("postman");
        }
    }
    if let Some(Value::Array(variables)) = value.get_mut("variables") {
        variables.retain(|variable| {
            !variable["name"]
                .as_str()
                .is_some_and(|name| name.starts_with("vault-"))
        });
        if variables.is_empty() {
            value.as_object_mut().unwrap().remove("variables");
        }
    }
    value
}

fn settle(value: &mut Value, sent: bool) {
    match value {
        Value::String(text) => {
            *text = text.replace(":///", "://");
            if sent {
                *text = text.replace("{{vault:", "{{vault-");
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| settle(item, sent)),
        Value::Object(map) => map.iter_mut().for_each(|(key, value)| {
            let skipped = ["scripts", "description", "examples"].contains(&key.as_str());
            settle(value, sent && !skipped);
        }),
        _ => {}
    }
}

/// Chỗ khác đầu tiên. ID không tính vì mỗi lần nhập đặt lại.
fn difference(before: &Tree, after: &Tree) -> Option<String> {
    if expected(&before.doc) != expected(&after.doc) {
        let text = |doc: &Doc| expected(doc).to_string();
        let (before, after) = (text(&before.doc), text(&after.doc));
        let same = before
            .chars()
            .zip(after.chars())
            .take_while(|(a, b)| a == b)
            .count();
        let around = |text: &str| {
            text.chars()
                .skip(same.saturating_sub(60))
                .take(160)
                .collect::<String>()
        };
        return Some(format!("{}  ≠  {}", around(&before), around(&after)));
    }
    if before.children.len() != after.children.len() {
        return Some(format!("số phần tử con trong {}", before.doc.name()));
    }
    before
        .children
        .iter()
        .zip(&after.children)
        .find_map(|(before, after)| difference(before, after))
}

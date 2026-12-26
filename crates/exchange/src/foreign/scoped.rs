//! Biến chỉ có hiệu lực trong một folder hay một request. s1post không có bảng biến ở hai cấp đó, nên
//! script trước khi gửi đặt chúng.

use std::{
    collections::{BTreeSet, HashSet},
    sync::Arc,
};

use s1post_store::{Doc, Tree, VariableDoc};
use serde_json::Value;

use super::quote;
use crate::Bundle;

/// Lệnh đặt biến cho riêng lần gửi này.
pub(crate) fn set_before_send(name: &str, value: &Value) -> String {
    let written = match value {
        Value::String(text) if text.contains("{{") => {
            format!("pm.variables.replaceIn({})", quote(text))
        }
        Value::String(text) => quote(text),
        other => other.to_string(),
    };
    format!("pm.variables.set({}, {written});", quote(name))
}

/// Đặt `lines` lên đầu `script`.
pub(crate) fn prepend(mut lines: Vec<String>, script: &mut String) {
    if lines.is_empty() {
        return;
    }
    if !script.is_empty() {
        lines.push(std::mem::take(script));
    }
    *script = lines.join("\n");
}

/// Biến đặt bằng script còn nguyên tới hết lượt chạy collection, nên script của collection xóa `names`
/// trước mỗi request, kẻo giá trị của folder này dính sang request ở folder khác.
pub(crate) fn clear_between_requests(tree: &mut Tree, names: &BTreeSet<String>) {
    if names.is_empty() {
        return;
    }
    let names: Vec<String> = names.iter().map(|name| quote(name)).collect();
    if let Doc::Collection(doc) = Arc::make_mut(&mut tree.doc) {
        let lines = vec![
            "// Biến riêng của folder hay request không được dính sang request chạy sau."
                .to_owned(),
            format!(
                "for (const name of [{}]) pm.variables.unset(name);",
                names.join(", ")
            ),
        ];
        prepend(lines, &mut doc.scripts.before_request);
    }
}

/// Tên chưa ai dùng thì thành biến của collection. Tên đã có, ở collection hay ở một môi trường trong
/// `elsewhere`, thì script của folder đặt nó, để request trong folder vẫn nhận giá trị của folder. Những tên đó được
/// thêm vào `overridden`.
pub(crate) fn folder_variables(
    own: Vec<VariableDoc>,
    collection: &mut Vec<VariableDoc>,
    elsewhere: &HashSet<String>,
    overridden: &mut BTreeSet<String>,
    script: &mut String,
    at: &str,
    bundle: &mut Bundle,
) {
    let mut lines = vec![];
    for variable in own {
        let name = variable.name.clone();
        let known = collection.iter().find(|one| one.name == name);
        let is_same = known.is_some_and(|known| known.value == variable.value);
        let is_elsewhere = elsewhere.contains(&name);
        if known.is_none() && !is_elsewhere {
            collection.push(variable);
            bundle.note(
                at,
                format!("biến {name} của folder được chuyển lên collection"),
            );
        } else if variable.enabled && (is_elsewhere || !is_same) {
            lines.push(set_before_send(
                &name,
                variable.value.as_ref().unwrap_or(&Value::Null),
            ));
            bundle.note(
                at,
                format!(
                    "biến {name} của folder trùng tên một biến khác nên được đặt trong script trước \
                     khi gửi của folder"
                ),
            );
            overridden.insert(name);
        }
    }
    prepend(lines, script);
}

//! Địa chỉ gõ một dòng được tách ra như ô địa chỉ của app: query param và các đoạn `:tên` có bảng
//! riêng.

use s1post_model::UrlDef;
use s1post_store::{Field, RequestDoc};

pub fn set(doc: &mut RequestDoc, typed: &str) {
    let typed = typed.trim();
    let mut parts = UrlDef::parse(typed);
    let query = std::mem::take(&mut parts.query);
    doc.url = parts.text();
    // Dấu "?" không còn trong địa chỉ thì người dùng đã viết cả phần query, dù nó trống.
    if typed.contains('?') && !doc.url.contains('?') {
        let written = query
            .into_iter()
            .filter(|param| !param.key.is_empty() || param.value.is_some());
        let written = written.map(|param| Field {
            value: param.value,
            ..Field::new(param.key, "")
        });
        doc.params = merged(written.collect(), &doc.params);
    }
    let known = std::mem::take(&mut doc.path_params);
    for variable in &parts.variables {
        if doc.path_params.iter().any(|one| one.name == variable.key) {
            continue;
        }
        let old = known.iter().find(|one| one.name == variable.key);
        let field = old.map_or_else(|| Field::new(&variable.key, ""), Field::clone);
        doc.path_params.push(field);
    }
}

/// Giữ ghi chú của những param còn lại, và những dòng đang tắt vốn không hiện trong địa chỉ.
fn merged(mut written: Vec<Field>, old: &[Field]) -> Vec<Field> {
    let mut left: Vec<&Field> = old.iter().filter(|one| one.enabled).collect();
    for field in &mut written {
        if let Some(at) = left.iter().position(|one| one.name == field.name) {
            field.description.clone_from(&left.remove(at).description);
        }
    }
    written.extend(old.iter().filter(|one| !one.enabled).cloned());
    written
}

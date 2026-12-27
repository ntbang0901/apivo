//! Code của mock nằm ở file `.js` riêng, nhưng app gọi nó theo ô của mock để còn mở đúng chỗ.

use std::{collections::HashMap, sync::Arc};

use s1post_store::{Doc, StoreError, Workspace};

/// Ô của một mock chứa nội dung một file `.js`.
pub(super) struct MockCode {
    pub mock: String,
    pub doc: Arc<Doc>,
    pub pointer: String,
}

pub(super) fn is_mock_code(pointer: &str) -> bool {
    let is_listed = pointer.starts_with("/scenarios/") || pointer.starts_with("/helpers/");
    is_listed && pointer.ends_with("/code")
}

/// Các file code của mọi mock, theo đường dẫn tính từ thư mục workspace.
pub(super) fn mock_codes(files: &mut Workspace) -> Result<HashMap<String, MockCode>, StoreError> {
    let mut found = HashMap::new();
    for id in files.mocks() {
        let entry = files.get(id)?;
        let Doc::Mock(doc) = entry.doc.as_ref() else {
            continue;
        };
        let Some(home) = entry.path.parent() else {
            continue;
        };
        let home = home.strip_prefix(files.root()).unwrap_or(home);
        let home: Vec<_> = home.iter().map(|part| part.to_string_lossy()).collect();
        let home = home.join("/");
        let mut add = |file: String, pointer: String| {
            let code = MockCode {
                mock: id.clone(),
                doc: entry.doc.clone(),
                pointer,
            };
            found.insert(format!("{home}/{file}.js"), code);
        };
        for (index, one) in doc.scenarios.iter().enumerate() {
            if one.code.is_some() {
                add(one.name.clone(), format!("/scenarios/{index}/code"));
            }
        }
        for (index, one) in doc.helpers.iter().flatten().enumerate() {
            add(
                format!("lib/{}", one.name),
                format!("/helpers/{index}/code"),
            );
        }
    }
    Ok(found)
}

/// File `.js` này của một mock hay của thư mục các mock dùng chung. `path` tính từ thư mục workspace.
pub(super) fn is_script_of_mocks(path: &str, is_mock: impl Fn(&str) -> bool) -> bool {
    let mut parts = path.split('/');
    if parts.next() != Some("mocks") || !path.ends_with(".js") || path.contains("/node_modules/") {
        return false;
    }
    let home = parts.next().unwrap_or_default();
    parts.next().is_some() && (home == "_lib" || is_mock(&format!("mocks/{home}/mock.yaml")))
}

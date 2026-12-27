//! Code của mock nằm ở file `.js` riêng, nhưng app gọi nó theo ô của mock để còn mở đúng chỗ.

use std::{collections::HashMap, sync::Arc};

use s1post_store::{Doc, StoreError, Workspace};

/// Ô của một mock chứa nội dung một file `.js`.
pub struct MockCode {
    pub mock: String,
    pub doc: Arc<Doc>,
    pub pointer: String,
}

/// Các file code của mọi mock, theo đường dẫn tính từ thư mục workspace.
pub fn mock_codes(files: &Workspace) -> Result<HashMap<String, MockCode>, StoreError> {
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

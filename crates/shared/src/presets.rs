//! Mẫu header lấy từ nơi khác vào workspace.

use s1post_store::{HeaderPreset, new_id};

/// Thêm mẫu từ nơi khác. Mẫu đã có y hệt thì bỏ qua, trùng tên mà khác nội dung thì đánh số. Trả về ID
/// của những mẫu đã thêm.
pub fn add_missing(presets: &mut Vec<HeaderPreset>, incoming: &[HeaderPreset]) -> Vec<String> {
    let mut added = vec![];
    for one in incoming {
        let same = |old: &HeaderPreset| old.name == one.name && old.headers == one.headers;
        if presets.iter().any(same) {
            continue;
        }
        let taken = |name: &str| {
            let name = name.to_lowercase();
            presets.iter().any(|old| old.name.to_lowercase() == name)
        };
        let mut name = one.name.clone();
        let mut number = 1;
        while taken(&name) {
            number += 1;
            name = format!("{} ({number})", one.name);
        }
        let id = new_id();
        added.push(id.clone());
        presets.push(HeaderPreset {
            id,
            name,
            headers: one.headers.clone(),
        });
    }
    added
}

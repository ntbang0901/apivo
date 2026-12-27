//! File import đi theo file được chọn, để bản chép vào workspace biên dịch được như ở chỗ cũ.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Mutex,
};

use s1post_grpc::Schema;

use super::{
    disk::Disk,
    files::{Picked, bounded, clean},
};
use crate::ApiError;

#[derive(Default)]
pub(super) struct Around {
    /// Những file được import mà người dùng không chọn, đặt tên như dòng `import` gọi.
    pub files: Vec<(String, Vec<u8>)>,
    /// Có dòng `import` tính từ gốc thư mục chép vào, không phải từ thư mục được chọn.
    pub from_top: bool,
}

/// Tìm import quanh chỗ cũ của `picked`, và đặt lại tên cho file được chọn đích danh theo cách các
/// file khác gọi nó, để không file nào phải nằm ở hai nơi.
pub(super) fn imports(picked: &mut [Picked]) -> Result<Around, ApiError> {
    let text = |path: &PathBuf| path.to_string_lossy().replace('\\', "/");
    let protos: Vec<String> = picked
        .iter()
        .filter(|file| file.name.ends_with(".proto"))
        .map(|file| text(&file.path))
        .collect();
    if protos.is_empty() {
        return Ok(Around::default());
    }
    // Đường dẫn ở đây đều đầy đủ, nên gốc không có tác dụng.
    let disk = Disk {
        root: PathBuf::new(),
        seen: Mutex::default(),
    };
    let used = Schema::files_used(&disk, &protos, &[]);
    let names: HashMap<&str, &str> = used
        .iter()
        .map(|(name, path)| (path.as_str(), name.as_str()))
        .collect();
    let mut around = Around::default();
    for file in picked.iter_mut() {
        let path = text(&file.path);
        let Some(&name) = names.get(path.as_str()) else {
            continue;
        };
        // Trùng tên thì tên đưa ra là cả đường dẫn, không để nó thành thư mục trong workspace.
        if name == path.trim_start_matches('/') {
            continue;
        }
        if file.direct {
            if matches!(clean(name), Ok(Some(_))) {
                name.clone_into(&mut file.name);
            }
        } else if name == file.name && name.contains('/') {
            around.from_top = true;
        }
    }
    let here: HashSet<String> = picked.iter().map(|file| text(&file.path)).collect();
    for (name, path) in &used {
        // Tên đi ra ngoài thư mục chép vào thì để báo thiếu, không ghi ra chỗ khác.
        if here.contains(path) || !matches!(clean(name), Ok(Some(_))) {
            continue;
        }
        let content = bounded(&PathBuf::from(path), name)?;
        around.files.push((name.clone(), content));
        around.from_top = true;
    }
    Ok(around)
}

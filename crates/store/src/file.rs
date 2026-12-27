//! Một file riêng lẻ của workspace, đọc và viết ngoài cây: bản cũ trong Git, lịch sử, chỗ đang ghép.

use crate::{
    Doc, Kind, Problem, StoreError,
    workspace::{carry, item_text, read_item},
};

/// Nội dung một file đã đọc được.
#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    pub id: Option<String>,
    pub order: Option<i64>,
    pub doc: Doc,
}

/// Loại phần tử nằm ở đường dẫn này, tính từ gốc workspace và dùng `/`. `None` khi file không phải
/// một phần tử.
pub fn kind_of(path: &str) -> Option<Kind> {
    let parts: Vec<&str> = path.split('/').collect();
    let name = parts.last()?.strip_suffix(".yaml")?;
    if parts.iter().any(|part| part.starts_with('.')) {
        return None;
    }
    match parts.as_slice() {
        ["globals.yaml"] | ["environments", _] => Some(Kind::Environment),
        ["collections", _, _] if name == "collection" => Some(Kind::Collection),
        ["collections", _, .., _, _] if name == "folder" => Some(Kind::Folder),
        ["collections", _, .., _] if name != "collection" && name != "folder" => {
            Some(Kind::Request)
        }
        // Thư mục con của `datasets/` chỉ chứa file dữ liệu.
        ["datasets", _] => Some(Kind::Dataset),
        ["mocks", _, "mock.yaml"] => Some(Kind::Mock),
        _ => None,
    }
}

pub fn parse_file(kind: Kind, bytes: &[u8]) -> Result<Parsed, Problem> {
    let loaded = read_item(kind, bytes)?;
    Ok(Parsed {
        id: loaded.0,
        order: loaded.1,
        doc: loaded.2,
    })
}

/// Chữ sẽ nằm trong file, đã bỏ giá trị bí mật.
pub fn file_text(id: &str, order: i64, doc: &Doc) -> Result<String, StoreError> {
    item_text(id, order, doc)
}

/// [`file_text`] cho một file thay chỗ những bản `before`. Chú thích người dùng viết tay trong file
/// dataset được giữ lại.
pub fn file_text_after(
    id: &str,
    order: i64,
    doc: &Doc,
    before: &[&str],
) -> Result<String, StoreError> {
    let text = file_text(id, order, doc)?;
    Ok(match doc {
        Doc::Dataset(_) => before.iter().fold(text, |text, old| carry(old, &text)),
        _ => text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_of_a_file_tells_what_it_is() {
        for (path, kind) in [
            ("collections/a/collection.yaml", Some(Kind::Collection)),
            ("collections/a/b/folder.yaml", Some(Kind::Folder)),
            ("collections/a/b/c.yaml", Some(Kind::Request)),
            ("collections/a/c.yaml", Some(Kind::Request)),
            ("collections/a/folder.yaml", None),
            ("collections/a/b/collection.yaml", None),
            ("collections/c.yaml", None),
            ("environments/thu.yaml", Some(Kind::Environment)),
            ("globals.yaml", Some(Kind::Environment)),
            ("datasets/khach.yaml", Some(Kind::Dataset)),
            ("datasets/files/khach.yaml", None),
            ("datasets/files/khach.csv", None),
            ("mocks/don-hang/mock.yaml", Some(Kind::Mock)),
            ("mocks/don-hang/khac.yaml", None),
            ("mocks/mock.yaml", None),
            ("s1post.yaml", None),
            ("collections/a/.s1post-1.yaml", None),
            ("collections/a/du-lieu.csv", None),
        ] {
            assert_eq!(kind_of(path), kind, "{path}");
        }
    }
}

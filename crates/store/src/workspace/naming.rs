use std::{collections::HashSet, path::Path};

/// Tên file của phần mô tả collection và folder, nên không dùng cho request được.
pub(super) const COLLECTION_FILE: &str = "collection.yaml";
pub(super) const FOLDER_FILE: &str = "folder.yaml";
/// Mock là một thư mục, vì ngoài file mô tả còn chứa được file khác.
pub(super) const MOCK_FILE: &str = "mock.yaml";
pub(super) const EXTENSION: &str = "yaml";

/// Windows không cho đặt các tên này, mà thư mục có thể được mở trên máy khác qua Git.
const RESERVED: [&str; 24] = [
    "collection",
    "folder",
    "con",
    "prn",
    "aux",
    "nul",
    "com1",
    "com2",
    "com3",
    "com4",
    "com5",
    "com6",
    "com7",
    "com8",
    "com9",
    "lpt1",
    "lpt2",
    "lpt3",
    "lpt4",
    "lpt5",
    "lpt6",
    "lpt7",
    "lpt8",
    "lpt9",
];
const LONGEST: usize = 60;

/// Tên này đặt được trên mọi hệ điều hành, kể cả Windows. `stem` là tên không kèm đuôi.
pub fn is_portable(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().to_lowercase();
    // "collection" và "folder" chỉ là tên app để dành, hệ điều hành nào cũng đặt được.
    let is_device = RESERVED.iter().skip(2).any(|reserved| *reserved == stem);
    !is_device
        && !name.ends_with([' ', '.'])
        && !name.contains(['<', '>', ':', '"', '\\', '|', '?', '*'])
        && !name.chars().any(char::is_control)
}

/// Tên file không dấu, đọc được, dùng được trên mọi hệ điều hành: "Tạo đơn hàng" thành
/// `tao-don-hang`.
pub(crate) fn slug(name: &str) -> String {
    let plain = deunicode::deunicode(name).to_lowercase();
    let mut slug = String::new();
    for part in plain
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
    {
        if !slug.is_empty() {
            slug.push('-');
        }
        slug.push_str(part);
        if slug.len() >= LONGEST {
            break;
        }
    }
    slug.truncate(LONGEST);
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "khong-ten".to_owned()
    } else {
        slug.to_owned()
    }
}

/// Tên chưa ai dùng trong thư mục. `taken` chứa tên viết thường, không kèm đuôi, vì macOS và Windows
/// coi hai tên khác nhau về hoa thường là một.
pub(super) fn free_name(name: &str, taken: &HashSet<String>) -> String {
    let base = slug(name);
    let free = |name: &str| !taken.contains(name) && !RESERVED.contains(&name);
    if free(&base) {
        return base;
    }
    (2..)
        .map(|number| format!("{base}-{number}"))
        .find(|name| free(name))
        .unwrap_or(base)
}

/// Tên đang dùng trong thư mục, viết thường và bỏ đuôi `.yaml`.
pub(super) fn taken(dir: &Path) -> HashSet<String> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| key(Path::new(&entry.file_name())))
        .collect()
}

/// Dạng của một tên file trong tập trả về từ `taken`.
pub(super) fn key(name: &Path) -> String {
    let name = name.to_string_lossy().to_lowercase();
    match name.strip_suffix(".yaml") {
        Some(stem) => stem.to_owned(),
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_is_readable_ascii() {
        assert_eq!(slug("Tạo đơn hàng"), "tao-don-hang");
        assert_eq!(slug("GET /users/:id"), "get-users-id");
        assert_eq!(slug("  Đăng nhập (OTP)  "), "dang-nhap-otp");
        assert_eq!(slug("???"), "khong-ten");
        assert!(slug(&"rất dài ".repeat(40)).len() <= LONGEST);
        assert!(!slug(&"a".repeat(200)).ends_with('-'));
    }

    #[test]
    fn free_name_avoids_used_and_reserved_names() {
        let taken = HashSet::from(["tao-don".to_owned(), "tao-don-2".to_owned()]);
        assert_eq!(free_name("Tạo đơn", &taken), "tao-don-3");
        assert_eq!(free_name("Collection", &HashSet::new()), "collection-2");
        assert_eq!(free_name("CON", &HashSet::new()), "con-2");
    }
}

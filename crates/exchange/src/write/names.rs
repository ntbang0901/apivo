use std::collections::HashSet;

/// Ký tự mà ít nhất một hệ điều hành không cho đặt trong tên file.
const BARRED: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
/// Windows coi các tên này là thiết bị, dù có đuôi gì.
const DEVICES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];
/// Tên file trên đĩa thường chỉ được 255 byte, mà chữ có dấu chiếm vài byte mỗi chữ.
const LONGEST: usize = 120;

/// Tên của phần tử thành tên file dùng được ở mọi nơi, giữ nguyên dấu tiếng Việt.
pub fn file_stem(name: &str) -> String {
    let mut stem: String = name
        .chars()
        .map(|c| match c {
            c if BARRED.contains(&c) || c.is_control() => '-',
            c => c,
        })
        .collect();
    let mut end = stem.len().min(LONGEST);
    while !stem.is_char_boundary(end) {
        end -= 1;
    }
    stem.truncate(end);
    let stem = stem.trim().trim_matches('.').trim();
    if stem.is_empty() {
        "khong-ten".into()
    } else if DEVICES.contains(&stem.to_lowercase().as_str()) {
        format!("{stem}_")
    } else {
        stem.into()
    }
}

/// Đặt tên file không trùng nhau. macOS và Windows coi hai tên khác hoa thường là một.
#[derive(Default)]
pub(super) struct Names(HashSet<String>);

impl Names {
    /// `ending` gồm cả dấu chấm, ví dụ `.postman_collection.json`.
    pub fn free(&mut self, folder: &str, name: &str, ending: &str) -> String {
        let stem = file_stem(name);
        let mut path = format!("{folder}{stem}{ending}");
        let mut number = 2;
        while !self.0.insert(path.to_lowercase()) {
            path = format!("{folder}{stem} ({number}){ending}");
            number += 1;
        }
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_becomes_a_file_name_that_every_system_accepts() {
        for (name, stem) in [
            ("Đơn hàng 😀", "Đơn hàng 😀"),
            ("a/b\\c: d?", "a-b-c- d-"),
            ("  ..  ", "khong-ten"),
            ("NUL", "NUL_"),
            ("dòng\nhai", "dòng-hai"),
        ] {
            assert_eq!(file_stem(name), stem);
        }
        assert!(file_stem(&"ố".repeat(500)).len() <= LONGEST);
    }

    #[test]
    fn equal_names_get_a_number() {
        let mut names = Names::default();
        assert_eq!(names.free("", "Shop", ".json"), "Shop.json");
        assert_eq!(names.free("", "shop", ".json"), "shop (2).json");
        assert_eq!(names.free("x/", "Shop", ".json"), "x/Shop.json");
    }
}

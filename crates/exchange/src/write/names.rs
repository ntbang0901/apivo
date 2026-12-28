use std::collections::HashSet;

/// Characters that at least one operating system does not allow in file names.
const BARRED: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
/// Windows treats these names as devices, whatever the extension.
const DEVICES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];
/// A file name on disk is usually limited to 255 bytes, and non-ASCII letters take several bytes each.
const LONGEST: usize = 120;

/// An item name into a file name usable everywhere, keeping diacritics.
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
        "untitled".into()
    } else if DEVICES.contains(&stem.to_lowercase().as_str()) {
        format!("{stem}_")
    } else {
        stem.into()
    }
}

/// Name files without clashes. macOS and Windows treat names differing only in case as one.
#[derive(Default)]
pub(super) struct Names(HashSet<String>);

impl Names {
    /// `ending` includes the dot, such as `.postman_collection.json`.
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
            ("  ..  ", "untitled"),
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

//! Những giá trị người dùng đã nói không phải bí mật, ghi trong workspace để cả nhóm dùng chung.
//!
//! File chỉ có mã băm kèm muối và lý do. Giá trị ngắn thì dò ngược được từ mã băm, nên chỉ ghi chỗ
//! nó đứng.

use std::fmt::Write;

use openssl::{rand::rand_bytes, sha::sha256};
use serde::{Deserialize, Serialize};

pub const IGNORE_FILE: &str = ".s1post-scan";
/// Giá trị ít ký tự hơn thì không lưu mã băm.
pub const SHORT: usize = 8;
const SALT_BYTES: usize = 16;

pub fn new_salt() -> String {
    let mut bytes = [0; SALT_BYTES];
    // Muối chỉ để hai máy không ra cùng một mã băm; không lấy được số ngẫu nhiên thì vẫn chạy.
    let _ = rand_bytes(&mut bytes);
    hex(&bytes)
}

pub fn hash(salt: &str, value: &str) -> String {
    hex(&sha256(format!("{salt}\0{value}").as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        // Ghi vào String thì không bao giờ hỏng.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// Một giá trị được bỏ qua.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ignored {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    /// ID của phần tử rồi tới JSON pointer, chỉ cho giá trị ngắn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ignores {
    pub salt: String,
    #[serde(default)]
    pub ignored: Vec<Ignored>,
}

impl Ignores {
    pub fn new() -> Self {
        Self {
            salt: new_salt(),
            ignored: vec![],
        }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| format!("file {IGNORE_FILE} hỏng: {error}"))
    }

    /// Mỗi mục một dòng và xếp theo mã, để hai người cùng thêm thì Git ghép được.
    pub fn to_text(&self) -> String {
        let mut lines: Vec<String> = self
            .ignored
            .iter()
            .filter_map(|one| serde_json::to_string(one).ok())
            .collect();
        lines.sort();
        let salt = serde_json::Value::from(self.salt.as_str());
        let body = lines
            .iter()
            .map(|line| format!("\n    {line}"))
            .collect::<Vec<_>>()
            .join(",");
        let end = if body.is_empty() { "" } else { "\n  " };
        format!("{{\n  \"salt\": {salt},\n  \"ignored\": [{body}{end}]\n}}\n")
    }

    /// `place` là ID của phần tử rồi tới JSON pointer.
    pub fn covers(&self, value: &str, place: &str) -> bool {
        let key = self.key(value, place);
        self.ignored
            .iter()
            .any(|one| (&one.hash, &one.place) == (&key.hash, &key.place))
    }

    pub fn add(&mut self, value: &str, place: &str, reason: &str) {
        self.remove(value, place);
        self.ignored.push(Ignored {
            reason: reason.trim().to_owned(),
            ..self.key(value, place)
        });
    }

    pub fn remove(&mut self, value: &str, place: &str) {
        let key = self.key(value, place);
        self.ignored
            .retain(|one| (&one.hash, &one.place) != (&key.hash, &key.place));
    }

    fn key(&self, value: &str, place: &str) -> Ignored {
        let is_short = value.chars().count() < SHORT;
        Ignored {
            hash: (!is_short).then(|| hash(&self.salt, value)),
            place: is_short.then(|| place.to_owned()),
            reason: String::new(),
        }
    }
}

impl Default for Ignores {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_never_holds_a_value() {
        let mut ignores = Ignores::new();
        ignores.add("một-giá-trị-dài", "a/url", "khóa công khai");
        ignores.add("1234567", "a/headers/0/value", "");
        let text = ignores.to_text();
        assert!(!text.contains("một-giá-trị-dài") && !text.contains("1234567"));
        let read = Ignores::parse(&text).unwrap();
        assert!(read.covers("một-giá-trị-dài", "chỗ khác"));
        // Giá trị ngắn chỉ được bỏ qua ở đúng chỗ đã đánh dấu.
        assert!(read.covers("1234567", "a/headers/0/value"));
        assert!(!read.covers("1234567", "b/url"));
        assert!(!read.covers("khác hẳn", "a/url"));
        let mut read = read;
        read.remove("một-giá-trị-dài", "");
        assert!(!read.covers("một-giá-trị-dài", "a/url"));
        assert!(Ignores::parse("{").is_err());
        assert_eq!(
            Ignores::parse(&Ignores::new().to_text()).unwrap().ignored,
            []
        );
    }
}

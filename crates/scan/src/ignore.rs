//! Values the user has marked as not secret, kept in the workspace so the whole team shares them.
//!
//! The file holds only a salted hash and the reason. A short value can be recovered from its hash, so
//! only the place where it stands is recorded.

use std::fmt::Write;

use openssl::{rand::rand_bytes, sha::sha256};
use serde::{Deserialize, Serialize};

pub const IGNORE_FILE: &str = ".apivo-scan";
/// A value with fewer characters gets no hash stored.
pub const SHORT: usize = 8;
const SALT_BYTES: usize = 16;

pub fn new_salt() -> String {
    let mut bytes = [0; SALT_BYTES];
    // The salt only keeps two machines from producing the same hash; without randomness it still works.
    let _ = rand_bytes(&mut bytes);
    hex(&bytes)
}

pub fn hash(salt: &str, value: &str) -> String {
    hex(&sha256(format!("{salt}\0{value}").as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        // Writing into a String never fails.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// One ignored value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ignored {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    /// The item ID followed by a JSON pointer, only for short values.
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
        serde_json::from_str(text).map_err(|error| format!("{IGNORE_FILE} is corrupted: {error}"))
    }

    /// One entry per line, sorted by hash, so Git can merge additions from two people.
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

    /// `place` is the item ID followed by a JSON pointer.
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

    /// Takes in another list of the same workspace. `false` when it has a different salt, because
    /// hashes made with it mean nothing here.
    pub fn take_in(&mut self, other: Self) -> bool {
        if other.salt != self.salt {
            return false;
        }
        for one in other.ignored {
            let is_same = |kept: &Ignored| (&kept.hash, &kept.place) == (&one.hash, &one.place);
            if !self.ignored.iter().any(is_same) {
                self.ignored.push(one);
            }
        }
        true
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
        // A short value is ignored only at the exact place that was marked.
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

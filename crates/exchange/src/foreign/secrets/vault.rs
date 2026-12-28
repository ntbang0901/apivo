use std::collections::{BTreeSet, HashMap};

use super::address::is_password;
use crate::looks_secret;

/// A shorter value easily matches ordinary text, so only the field holding it is replaced.
const DISTINCT: usize = 8;

#[derive(Default)]
pub(super) struct Vault {
    /// Values and the variables holding them, longest first.
    known: Vec<(String, String)>,
    /// Distinctive secrets, grouped by their first four bytes, longest first. A large HAR file has thousands of cookies and
    /// thousands of bodies; searching every cookie in every body takes seconds.
    starts: HashMap<[u8; 4], Vec<(String, String)>>,
    taken: BTreeSet<String>,
    /// Next number for naming `token2`, `token3`… per stem.
    numbers: HashMap<String, usize>,
    added: Vec<(String, String)>,
}

impl Vault {
    pub(super) fn reserve(&mut self, name: &str) {
        self.taken.insert(name.to_owned());
    }

    pub(super) fn learn(&mut self, value: &str, name: &str) {
        // Longest first: replacing a token contained in a longer one first would leave the tail in the file.
        let insert = |list: &mut Vec<(String, String)>| {
            let at = list.partition_point(|(known, _)| known.len() >= value.len());
            list.insert(at, (value.to_owned(), name.to_owned()));
        };
        insert(&mut self.known);
        if is_distinct(value)
            && let Some(start) = value.as_bytes().first_chunk()
        {
            insert(self.starts.entry(*start).or_default());
        }
    }

    pub(super) fn into_added(self) -> Vec<(String, String)> {
        self.added
    }

    /// Name of the variable holding `value`, creating one from `wanted` if needed. `None` when the field is empty or
    /// already a `{{variable}}`.
    pub(super) fn name_for(&mut self, value: &str, wanted: &str) -> Option<String> {
        if value.trim().is_empty() || value.contains("{{") {
            return None;
        }
        let found = self.known.iter().find(|(known, _)| known == value);
        Some(match found {
            Some((_, name)) => name.clone(),
            None => {
                let name = self.free(wanted);
                self.learn(value, &name);
                self.added.push((name.clone(), value.to_owned()));
                name
            }
        })
    }

    /// The text that stands in for `value`.
    pub(super) fn keep(&mut self, value: &str, wanted: &str) -> Option<String> {
        self.name_for(value, wanted)
            .map(|name| format!("{{{{{name}}}}}"))
    }

    fn free(&mut self, wanted: &str) -> String {
        let mut name = wanted.to_owned();
        let number = self.numbers.entry(name.clone()).or_insert(2);
        while self.taken.contains(&name) {
            name = format!("{wanted}{number}");
            *number += 1;
        }
        self.taken.insert(name.clone());
        name
    }

    pub(super) fn replace(&mut self, value: &mut String, name: &str) {
        if let Some(new) = self.keep(value, name) {
            *value = new;
        }
    }

    pub(super) fn distinct(&self) -> impl Iterator<Item = (&str, &str)> {
        self.known
            .iter()
            .filter(|(value, _)| is_distinct(value))
            .map(|(value, name)| (value.as_str(), name.as_str()))
    }

    /// Replace every remaining verbatim copy of a known secret.
    pub(super) fn scrub(&self, text: &mut String) {
        if self.starts.is_empty() {
            return;
        }
        let bytes = text.as_bytes();
        let mut out = String::new();
        let (mut copied, mut at) = (0, 0);
        while let Some(start) = bytes.get(at..).and_then(|rest| rest.first_chunk()) {
            let known = self.starts.get(start).and_then(|list| {
                list.iter()
                    .find(|(value, _)| bytes[at..].starts_with(value.as_bytes()))
            });
            match known {
                Some((value, name)) => {
                    out.push_str(&text[copied..at]);
                    out.push_str(&format!("{{{{{name}}}}}"));
                    at += value.len();
                    copied = at;
                }
                None => at += 1,
            }
        }
        if copied > 0 {
            out.push_str(&text[copied..]);
            *text = out;
        }
    }
}

/// Distinctive enough to replace wherever it shows up. A common word such as `password` is not, or field names and
/// paths would be replaced too.
fn is_distinct(value: &str) -> bool {
    let is_word = value.len() < 2 * DISTINCT && value.chars().all(|c| c.is_ascii_alphabetic());
    value.len() >= DISTINCT && !is_word
}

/// Whether a literal next to a secret-sounding name is worth hiding. A password is one even when
/// short; `token_type: "Bearer"` is not a secret.
pub(super) fn worth_hiding(name: &str, value: &str) -> bool {
    let is_password = is_password(name);
    // `tokenKey = "access_token"` records the name of a container, not a value. Under a password name,
    // `my-secret-pass` is still a password.
    let names_a_slot =
        !is_password && looks_secret(value, "") && !value.contains(|c: char| c.is_ascii_digit());
    !value.is_empty()
        && !value.contains("{{")
        && (value.len() >= DISTINCT || is_password && value.len() >= 4)
        && !names_a_slot
        && !value.eq_ignore_ascii_case(name)
}

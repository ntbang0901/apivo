//! Replace copies of secrets hidden elsewhere with variable names.

use std::collections::HashSet;

use s1post_store::Tree;

use super::literals::literals;
use crate::{
    DataFile,
    legacy::{rewrite::rewrite, variables::Variables},
};

/// A value distinctive enough to replace elsewhere without hitting ordinary text.
fn is_distinct(value: &str) -> bool {
    value.len() >= HEAD && !value.chars().all(|letter| letter.is_ascii_lowercase())
}

const HEAD: usize = 6;

/// The secrets of a whole project. A large project has hundreds of secrets and thousands of requests, so each piece of
/// text is skimmed once to see what needs replacing before trying each secret.
struct Secrets<'a> {
    list: Vec<Secret<'a>>,
    heads: HashSet<&'a [u8]>,
    /// The first two bytes of each value.
    pairs: Vec<bool>,
}

impl<'a> Secrets<'a> {
    fn new(list: Vec<Secret<'a>>) -> Self {
        let heads: HashSet<&[u8]> = list
            .iter()
            .map(|one| &one.value.as_bytes()[..HEAD])
            .collect();
        let mut pairs = vec![false; 1 << 16];
        for head in &heads {
            pairs[pair(head)] = true;
        }
        Self { list, heads, pairs }
    }

    /// Secrets that may be present in `text`.
    fn near(&self, text: &str) -> Vec<&Secret<'a>> {
        let found: HashSet<&[u8]> = text
            .as_bytes()
            .windows(HEAD)
            .filter(|window| self.pairs[pair(window)] && self.heads.contains(window))
            .collect();
        self.list
            .iter()
            .filter(|one| found.contains(&one.value.as_bytes()[..HEAD]))
            .collect()
    }
}

fn pair(bytes: &[u8]) -> usize {
    usize::from(bytes[0]) << 8 | usize::from(bytes[1])
}

/// A secret value still copied elsewhere.
struct Secret<'a> {
    value: &'a str,
    placeholder: String,
    /// Letters only, so it may match a name in a script or JSON.
    is_word: bool,
}

impl Secret<'_> {
    /// `None` when nothing needs replacing. A letters-only value is only replaced where it stands as a value:
    /// not part of a word or a path, nor a field name.
    fn replaced(&self, text: &str) -> Option<String> {
        if !text.contains(self.value) {
            return None;
        }
        if !self.is_word {
            return Some(text.replace(self.value, &self.placeholder));
        }
        let part = |c: char| c.is_alphanumeric() || c == '_';
        let mut out = String::new();
        let mut copied = 0;
        for (at, _) in text.match_indices(self.value) {
            let before = text[..at].chars().next_back();
            let after = &text[at + self.value.len()..];
            let quoted_key = after
                .strip_prefix(['"', '\''])
                .is_some_and(|rest| rest.trim_start().starts_with(':'));
            let is_name = before.is_some_and(|c| part(c) || matches!(c, '.' | '/' | '<'))
                || after.starts_with(part)
                || after.starts_with('=')
                || quoted_key;
            if !is_name {
                out.push_str(&text[copied..at]);
                out.push_str(&self.placeholder);
                copied = at + self.value.len();
            }
        }
        (copied > 0).then(|| out + &text[copied..])
    }
}

/// In a script `{{variables}}` inside a string are not replaced, so the string has to become a call.
fn in_script(code: &str, secrets: &Secrets) -> Option<String> {
    let secrets = secrets.near(code);
    if !secrets.iter().any(|secret| code.contains(secret.value)) {
        return None;
    }
    let mut out = String::with_capacity(code.len());
    let mut copied = 0;
    for literal in literals(code) {
        let after = code[literal.end..].trim_start();
        let is_wrapped = code[..literal.start].ends_with("replaceIn(");
        let raw = &code[literal.start + 1..literal.end - 1];
        let changed = secrets.iter().fold(None, |known: Option<String>, secret| {
            secret.replaced(known.as_deref().unwrap_or(raw)).or(known)
        });
        let Some(changed) = changed.filter(|_| !is_wrapped && !after.starts_with(':')) else {
            continue;
        };
        let quote = &code[literal.start..=literal.start];
        out.push_str(&code[copied..literal.start]);
        out += &format!("pm.variables.replaceIn({quote}{changed}{quote})");
        copied = literal.end;
    }
    out.push_str(&code[copied..]);
    for secret in secrets {
        if let Some(replaced) = secret.replaced(&out) {
            out = replaced;
        }
    }
    (out != code).then_some(out)
}

/// Secrets still copied verbatim elsewhere, such as in scripts or descriptions, become variable names too.
pub fn sweep(tree: &mut Tree, files: &mut [DataFile], variables: &Variables) {
    // Text equal to a variable name, such as `accessToken`, is a field name written where the value goes.
    let is_name = |value: &str| {
        variables.list.iter().any(|one| {
            let before = one.name.strip_suffix(value);
            before.is_some_and(|before| before.is_empty() || before.ends_with('_'))
        })
    };
    let found: Vec<Secret> = variables
        .secrets
        .iter()
        .filter(|(value, _)| is_distinct(value))
        .map(|(value, name)| Secret {
            value,
            placeholder: format!("{{{{{name}}}}}"),
            is_word: value.chars().all(|c| c.is_alphabetic() || c == '_'),
        })
        .filter(|secret| !(secret.is_word && is_name(secret.value)))
        .collect();
    if found.is_empty() {
        return;
    }
    let secrets = Secrets::new(found);
    let in_text = |text: &str| {
        let near = secrets.near(text).into_iter();
        near.fold(None, |known: Option<String>, secret| {
            secret.replaced(known.as_deref().unwrap_or(text)).or(known)
        })
    };
    rewrite(tree, &in_text, &|code| in_script(code, &secrets));
    for file in files {
        for secret in secrets.near(&file.text) {
            if let Some(replaced) = secret.replaced(&file.text) {
                file.text = replaced;
            }
        }
    }
}

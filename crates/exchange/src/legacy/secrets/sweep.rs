//! Chép lại bí mật đã giấu ở chỗ khác thành tên biến.

use std::{collections::HashSet, sync::Arc};

use s1post_store::{Doc, Tree};
use serde_json::Value;

use super::literals::literals;
use crate::{DataFile, legacy::variables::Variables};

/// Giá trị đủ riêng để thay ở chỗ khác mà không đụng nhầm chữ thường.
fn is_distinct(value: &str) -> bool {
    value.len() >= HEAD && !value.chars().all(|letter| letter.is_ascii_lowercase())
}

const HEAD: usize = 6;

/// Danh sách bí mật của cả project. Project lớn có hàng trăm bí mật và hàng nghìn request, nên mỗi đoạn
/// chữ được lướt một lần để biết có gì phải thay, trước khi thử từng bí mật.
struct Secrets<'a> {
    list: Vec<Secret<'a>>,
    heads: HashSet<&'a [u8]>,
    /// Hai byte đầu của mỗi giá trị.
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

    /// Những bí mật có thể nằm trong `text`.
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

/// Một giá trị bí mật còn chép ở chỗ khác.
struct Secret<'a> {
    value: &'a str,
    placeholder: String,
    /// Chỉ gồm chữ cái, có thể trùng một tên trong script hay JSON.
    is_word: bool,
}

impl Secret<'_> {
    /// `None` khi không có chỗ nào phải thay. Giá trị chỉ gồm chữ thì chỉ thay chỗ nó đứng làm giá trị:
    /// không phải một phần của từ, của đường dẫn, hay tên của trường.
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

/// Trong script, `{{biến}}` nằm trong chuỗi không tự thay nên chuỗi đó phải thành lời gọi.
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

/// Bí mật còn chép nguyên ở chỗ khác, như trong script hay mô tả, cũng thành tên biến.
pub fn sweep(tree: &mut Tree, files: &mut [DataFile], variables: &Variables) {
    // Chữ trùng tên một biến, như `accessToken`, là tên trường viết vào chỗ giá trị.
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
    sweep_tree(tree, &secrets);
    for file in files {
        for secret in secrets.near(&file.text) {
            if let Some(replaced) = secret.replaced(&file.text) {
                file.text = replaced;
            }
        }
    }
}

fn sweep_tree(tree: &mut Tree, secrets: &Secrets) {
    let cleaned = match tree.doc.as_ref() {
        Doc::Request(doc) => scrub(&**doc, secrets).map(|doc| Doc::Request(Box::new(doc))),
        Doc::Folder(doc) => scrub(doc, secrets).map(Doc::Folder),
        Doc::Collection(doc) => scrub(doc, secrets).map(Doc::Collection),
        Doc::Environment(_) => None,
    };
    if let Some(doc) = cleaned {
        tree.doc = Arc::new(doc);
    }
    for child in &mut tree.children {
        sweep_tree(child, secrets);
    }
}

/// `None` khi không có gì phải thay. `variables` là nơi giữ chính giá trị bí mật nên để nguyên.
fn scrub<T: serde::Serialize + serde::de::DeserializeOwned>(
    doc: &T,
    secrets: &Secrets,
) -> Option<T> {
    fn walk(value: &mut Value, secrets: &Secrets, changed: &mut bool) {
        match value {
            Value::String(text) => {
                for secret in secrets.near(text) {
                    if let Some(replaced) = secret.replaced(text) {
                        *text = replaced;
                        *changed = true;
                    }
                }
            }
            Value::Array(items) => {
                for item in items {
                    walk(item, secrets, changed);
                }
            }
            Value::Object(map) => {
                for (key, value) in map {
                    match (key.as_str(), value) {
                        ("variables", _) => {}
                        ("scripts", Value::Object(scripts)) => {
                            for code in scripts.values_mut() {
                                if let Value::String(text) = code
                                    && let Some(replaced) = in_script(text, secrets)
                                {
                                    *text = replaced;
                                    *changed = true;
                                }
                            }
                        }
                        (_, value) => walk(value, secrets, changed),
                    }
                }
            }
            _ => {}
        }
    }
    let mut value = serde_json::to_value(doc).ok()?;
    let mut changed = false;
    walk(&mut value, secrets, &mut changed);
    if !changed {
        return None;
    }
    serde_json::from_value(value).ok()
}

//! Tokens carried in addresses (`?access_token=…`, `#id_token=…`) and form-like text, wherever they are
//! copied: headers, response bodies, group names taken from page addresses.

use crate::looks_secret;

pub(super) fn hide(text: &mut String, change: &mut dyn FnMut(&str, &str) -> Option<String>) {
    // Form-like text has no `?` before the first pair.
    let is_form = !text.starts_with(['<', '{', '[']) && !text.contains(char::is_whitespace);
    let starts = text.match_indices(['?', '&', '#']).map(|(at, _)| at + 1);
    let mut changes = vec![];
    for start in is_form.then_some(0).into_iter().chain(starts) {
        // In XML and HTML `&` is written `&amp;`.
        let rest = &text[start..];
        let rest = rest.strip_prefix("amp;").unwrap_or(rest);
        let end = rest
            .find(|c: char| "?&#\"'<>\\".contains(c) || c.is_whitespace())
            .unwrap_or(rest.len());
        let Some((name, value)) = rest[..end].split_once('=') else {
            continue;
        };
        if !worth_masking(name, value) {
            continue;
        }
        if let Some(new) = change(name, value) {
            let at = text.len() - rest.len() + name.len() + 1;
            changes.push((at..at + value.len(), new));
        }
    }
    for (range, new) in changes.into_iter().rev() {
        text.replace_range(range, &new);
    }
}

/// The name already says this is secret. A password is one even when short, while `token_type=bearer` is not.
pub(super) fn worth_masking(name: &str, value: &str) -> bool {
    let is_password = is_password(name);
    let long_enough = value.len() >= 8 || is_password && !value.is_empty();
    long_enough && looks_secret(name, "") && !value.contains("{{")
}

pub(super) fn is_password(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["pass", "pwd"].iter().any(|word| name.contains(word))
}

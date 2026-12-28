//! Java regular expressions into JavaScript `RegExp`.

use super::script::literal;

/// Split off the flags at the start of a Java expression, such as `(?i)`, which JavaScript rejects there.
fn split(pattern: &str) -> (&str, &str) {
    let Some(rest) = pattern.strip_prefix("(?") else {
        return (pattern, "");
    };
    match rest.split_once(')') {
        Some((flags, rest)) if !flags.is_empty() && flags.chars().all(|c| "ims".contains(c)) => {
            (rest, flags)
        }
        _ => (pattern, ""),
    }
}

/// Match anywhere.
pub fn anywhere(pattern: &str, flags: &str) -> String {
    let (pattern, own) = split(pattern);
    build(pattern, flags, own)
}

/// Must match the whole string.
pub fn whole(pattern: &str) -> String {
    let (pattern, own) = split(pattern);
    build(&format!("^(?:{pattern})$"), "", own)
}

/// JavaScript rejects a flag written twice.
fn build(pattern: &str, flags: &str, own: &str) -> String {
    let mut all = flags.to_owned();
    for flag in own.chars() {
        if !all.contains(flag) {
            all.push(flag);
        }
    }
    match all.as_str() {
        "" => format!("new RegExp({})", literal(pattern)),
        all => format!("new RegExp({}, '{all}')", literal(pattern)),
    }
}

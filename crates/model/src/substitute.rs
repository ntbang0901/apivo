use std::{collections::HashSet, ops::Range};

use serde_json::Value;

/// Postman thay tối đa ngần này lượt. Đổi số này là đổi kết quả của biến lồng sâu.
const MAX_PASSES: usize = 19;

/// Biến trỏ vào chính nó nhiều lần làm chữ dài gấp bội sau mỗi lượt; dài thêm tới mức này thì dừng.
/// Không tính lượt đầu: một biến được phép chứa cả một file lớn.
const MAX_GROWTH: usize = 64 << 20;

/// Nơi tra giá trị biến.
pub trait Lookup {
    fn get(&self, name: &str) -> Option<String>;
}

impl<F: Fn(&str) -> Option<String>> Lookup for F {
    fn get(&self, name: &str) -> Option<String> {
        self(name)
    }
}

/// Thay `{{tên}}` trong chuỗi, kể cả biến lồng nhau như `{{a{{b}}}}`.
/// Không tìm thấy thì giữ nguyên chữ và thêm tên vào `missing`, mỗi tên một lần.
pub fn substitute(text: &str, lookup: &dyn Lookup, missing: &mut Vec<String>) -> String {
    let Some(mut text) = one_pass(text, lookup, missing, usize::MAX) else {
        return text.to_owned();
    };
    let limit = text.len() + MAX_GROWTH;
    for _ in 1..MAX_PASSES {
        match one_pass(&text, lookup, missing, limit) {
            Some(next) => text = next,
            None => break,
        }
        if text.len() > limit {
            break;
        }
    }
    text
}

/// `None` khi không thay được gì. Kết quả dài quá `limit` thì phần còn lại để nguyên.
fn one_pass(
    text: &str,
    lookup: &dyn Lookup,
    missing: &mut Vec<String>,
    limit: usize,
) -> Option<String> {
    let mut out = String::new();
    let mut copied = 0;
    let mut at = 0;
    // Có body chứa hàng chục nghìn tên lạ, nên không dò tuần tự trong `missing`.
    let mut known: Option<HashSet<String>> = None;
    while let Some(token) = next_token(text, at) {
        at = token.end;
        let name = &text[token.start + 2..token.end - 2];
        match lookup.get(name) {
            Some(value) => {
                out.push_str(&text[copied..token.start]);
                out.push_str(&value);
                copied = token.end;
                if out.len() > limit {
                    break;
                }
            }
            None => {
                let known = known.get_or_insert_with(|| missing.iter().cloned().collect());
                if known.insert(name.to_owned()) {
                    missing.push(name.to_owned());
                }
            }
        }
    }
    (copied > 0).then(|| out + &text[copied..])
}

/// Thay biến trong mọi chuỗi nằm bên trong một giá trị JSON.
pub(crate) fn substitute_value(
    value: &Value,
    lookup: &dyn Lookup,
    missing: &mut Vec<String>,
) -> Value {
    match value {
        Value::String(text) => Value::String(substitute(text, lookup, missing)),
        Value::Array(items) => items
            .iter()
            .map(|item| substitute_value(item, lookup, missing))
            .collect(),
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| (key.clone(), substitute_value(value, lookup, missing)))
            .collect(),
        other => other.clone(),
    }
}

/// Tên các biến còn nằm trong chuỗi.
pub fn variable_names(text: &str) -> impl Iterator<Item = &str> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let token = next_token(text, at)?;
        at = token.end;
        Some(&text[token.start + 2..token.end - 2])
    })
}

/// Vị trí của `{{tên}}` kế tiếp. Tên không chứa dấu ngoặc nhọn nào, nên với biến lồng nhau
/// phần trong cùng được thấy trước.
pub(crate) fn next_token(text: &str, from: usize) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    let mut at = from;
    while let Some(open) = text[at..].find("{{") {
        let start = at + open;
        let name = start + 2;
        let brace = name + text[name..].find(['{', '}'])?;
        if bytes[brace..].starts_with(b"}}") {
            return Some(start..brace + 2);
        }
        at = if brace == name { start + 1 } else { brace };
    }
    None
}

/// Các ký tự không nằm trong `{{tên}}`, kèm vị trí. Tên biến được phép chứa `/`, `?`, `:`…
/// nên khi tách URL phải bỏ qua chúng.
pub(crate) fn outside_tokens(text: &str) -> impl DoubleEndedIterator<Item = (usize, char)> {
    let mut found = vec![];
    let mut at = 0;
    loop {
        let token = next_token(text, at);
        let end = token.as_ref().map_or(text.len(), |token| token.start);
        found.extend(text[at..end].char_indices().map(|(i, c)| (at + i, c)));
        match token {
            Some(token) => at = token.end,
            None => return found.into_iter(),
        }
    }
}

/// Cắt ở mọi ký tự `separator` nằm ngoài `{{tên}}`.
pub(crate) fn split_outside(text: &str, separator: char) -> Vec<&str> {
    let mut parts = vec![];
    let mut start = 0;
    for (at, _) in outside_tokens(text).filter(|(_, c)| *c == separator) {
        parts.push(&text[start..at]);
        start = at + separator.len_utf8();
    }
    parts.push(&text[start..]);
    parts
}

/// Cắt đôi ở ký tự `separator` đầu tiên nằm ngoài `{{tên}}`.
pub(crate) fn split_once_outside(text: &str, separator: char) -> Option<(&str, &str)> {
    let (at, _) = outside_tokens(text).find(|(_, c)| *c == separator)?;
    Some((&text[..at], &text[at + separator.len_utf8()..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_only_outside_variables() {
        assert_eq!(
            split_outside("a/{{b/c}}/{d/e}", '/'),
            ["a", "{{b/c}}", "{d", "e}"]
        );
        assert_eq!(
            split_once_outside("{{a:b}}:c:d", ':'),
            Some(("{{a:b}}", "c:d"))
        );
        assert_eq!(split_once_outside("{{a:b}}", ':'), None);
        assert_eq!(split_outside("", '/'), [""]);
    }

    #[test]
    fn finds_the_innermost_variable() {
        let token = |text| next_token(text, 0).map(|range| &text[range]);
        assert_eq!(token("{{a{{b}}}}"), Some("{{b}}"));
        assert_eq!(token("{{{a}}}"), Some("{{a}}"));
        assert_eq!(token("{{a}b}}{{ c }}"), Some("{{ c }}"));
        assert_eq!(token("{{a}"), None);
        let names: Vec<_> = variable_names("{{a}}/{{b{{c}}}}/{{a}}").collect();
        assert_eq!(names, ["a", "c", "a"]);
    }
}

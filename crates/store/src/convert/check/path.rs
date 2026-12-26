//! Đọc JSONPath và XPath lúc sinh code, để đường dẫn viết sai được báo ngay khi soạn.

use serde_json::{Value, json};

/// JSONPath thành các bước: chữ là khóa, số là vị trí, `null` là mọi phần tử, `["id"]` là khóa `id`
/// ở bất cứ độ sâu nào. Trống là cả body.
pub(super) fn json(path: &str) -> Result<Vec<Value>, String> {
    let wrong = || match path.contains("{{") {
        true => format!("JSONPath không nhận {{{{biến}}}}: {path}"),
        false => format!("không đọc được JSONPath {path}; viết như $.items[0].id"),
    };
    let mut rest = path.trim();
    rest = rest.strip_prefix('$').unwrap_or(rest);
    let mut steps = vec![];
    let mut is_first = true;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("..") {
            let (name, after) = dot_name(after).ok_or_else(wrong)?;
            steps.push(json!([name]));
            rest = after;
        } else if let Some(after) = rest.strip_prefix('[') {
            let (step, after) = bracket(after).ok_or_else(wrong)?;
            steps.push(step);
            rest = after;
        } else {
            // Cho phép bỏ `$.` ở đầu, như `user.id`.
            let after = match rest.strip_prefix('.') {
                Some(after) => after,
                None if is_first && path.trim().starts_with(|c| c != '$') => rest,
                None => return Err(wrong()),
            };
            let (name, after) = dot_name(after).ok_or_else(wrong)?;
            steps.push(if name == "*" {
                Value::Null
            } else {
                name.into()
            });
            rest = after;
        }
        is_first = false;
    }
    Ok(steps)
}

fn dot_name(text: &str) -> Option<(&str, &str)> {
    let end = text.find(['.', '[']).unwrap_or(text.len());
    let (name, rest) = text.split_at(end);
    let name = name.trim();
    // Biến không được thay trong JSONPath. Khóa có thật mang tên như vậy thì viết trong `['…']`.
    (!name.is_empty() && !name.contains("{{")).then_some((name, rest))
}

/// Phần sau dấu `[`.
fn bracket(text: &str) -> Option<(Value, &str)> {
    let text = text.trim_start();
    if let Some(quote) = text.chars().next().filter(|c| matches!(c, '\'' | '"')) {
        let mut name = String::new();
        let mut chars = text[1..].char_indices();
        while let Some((at, c)) = chars.next() {
            if c == '\\' {
                name.push(match chars.next()?.1 {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    other => other,
                });
            } else if c == quote {
                let rest = text[at + 2..].trim_start().strip_prefix(']')?;
                return Some((name.into(), rest));
            } else {
                name.push(c);
            }
        }
        return None;
    }
    let (inside, rest) = text.split_once(']')?;
    let step = match inside.trim() {
        "*" => Value::Null,
        number => number.parse::<i64>().ok()?.into(),
    };
    Some((step, rest))
}

/// Một XPath: các bước `[ở mọi độ sâu, tên, điều kiện]` và thuộc tính cần lấy ở cuối.
pub(super) struct XPath {
    pub steps: Vec<Value>,
    pub attribute: Option<String>,
}

/// Chỉ nhận phần hay dùng để kiểm tra: `/a/b`, `//b`, `*`, `[2]`, `[last()]`, `[@k]`, `[@k='v']`,
/// `[tên='v']`, `[.='v']`, `[text()='v']`, `contains(…)`, `starts-with(…)`, `@thuộc_tính` và `text()`
/// ở cuối.
pub(super) fn xpath(path: &str) -> Result<XPath, String> {
    let wrong = || {
        format!(
            "XPath {path} dùng cú pháp chưa được hỗ trợ; viết như //item[1]/name, //a/@href hoặc \
             //li[contains(., 'chữ')]"
        )
    };
    let mut rest = path.trim();
    if !rest.starts_with('/') {
        return Err(wrong());
    }
    let mut found = XPath {
        steps: vec![],
        attribute: None,
    };
    while !rest.is_empty() {
        let is_deep = rest.starts_with("//");
        rest = rest
            .strip_prefix(if is_deep { "//" } else { "/" })
            .ok_or_else(wrong)?;
        if let Some(name) = rest.strip_prefix('@') {
            if !is_name(name) || is_deep || found.steps.is_empty() {
                return Err(wrong());
            }
            found.attribute = Some(name.to_owned());
            return Ok(found);
        }
        if rest == "text()" && !is_deep && !found.steps.is_empty() {
            return Ok(found);
        }
        let end = rest.find(['/', '[']).unwrap_or(rest.len());
        let (name, mut after) = rest.split_at(end);
        if name != "*" && !is_name(name) {
            return Err(wrong());
        }
        let mut conditions = vec![];
        while let Some(inside) = after.strip_prefix('[') {
            let end = closing(inside).ok_or_else(wrong)?;
            conditions.push(condition(inside[..end].trim()).ok_or_else(wrong)?);
            after = &inside[end + 1..];
        }
        found.steps.push(json!([is_deep, name, conditions]));
        rest = after;
    }
    if found.steps.is_empty() {
        return Err(wrong());
    }
    Ok(found)
}

fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
}

/// Vị trí dấu `]` đóng điều kiện, không tính dấu nằm trong chuỗi.
fn closing(text: &str) -> Option<usize> {
    let mut quote = None;
    for (at, c) in text.char_indices() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if matches!(c, '\'' | '"') => quote = Some(c),
            None if c == ']' => return Some(at),
            None => {}
        }
    }
    None
}

/// Số là vị trí tính từ 1, 0 là phần tử cuối; mảng là thứ cần có, kèm chữ phải khớp và cách khớp nếu
/// không phải là bằng đúng chữ đó.
fn condition(text: &str) -> Option<Value> {
    if text == "last()" {
        return Some(0.into());
    }
    if let Ok(position) = text.parse::<u32>() {
        return (position > 0).then(|| position.into());
    }
    for how in ["contains", "starts-with"] {
        let call = text.strip_prefix(how).map(str::trim_start);
        if let Some(inside) = call.and_then(|rest| rest.strip_prefix('(')) {
            let (name, value) = inside.strip_suffix(')')?.split_once(',')?;
            return Some(json!([subject(name)?, literal(value)?, how]));
        }
    }
    if let Some((name, value)) = text.split_once('=') {
        return Some(json!([subject(name)?, literal(value)?]));
    }
    // Đứng một mình thì phải là tên: `.` hay `text()` không nói phải thế nào.
    let name = subject(text).filter(|name| !matches!(*name, "." | "text()"))?;
    Some(json!([name]))
}

/// Thứ được so trong một điều kiện: chính nút đó, chữ của nó, một thuộc tính hay một phần tử con.
fn subject(text: &str) -> Option<&str> {
    let text = text.trim();
    let is_known =
        matches!(text, "." | "text()") || is_name(text.strip_prefix('@').unwrap_or(text));
    is_known.then_some(text)
}

/// Chuỗi trong một cặp nháy. XPath không có cách thoát nháy, nên nháy cùng loại nằm giữa là viết sai.
fn literal(text: &str) -> Option<&str> {
    let text = text.trim();
    let quote = text.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let inside = text.strip_prefix(quote)?.strip_suffix(quote)?;
    (!inside.contains(quote)).then_some(inside)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_paths_become_steps() {
        let steps = |path| Value::Array(json(path).unwrap());
        assert_eq!(steps("$"), json!([]));
        assert_eq!(steps(""), json!([]));
        assert_eq!(steps("$.items[0].id"), json!(["items", 0, "id"]));
        assert_eq!(steps("user.tên"), json!(["user", "tên"]));
        assert_eq!(steps("$['a b']['c\\'d']"), json!(["a b", "c'd"]));
        assert_eq!(steps("$.items[*].id"), json!(["items", null, "id"]));
        assert_eq!(steps("$.items.*"), json!(["items", null]));
        assert_eq!(steps("$..id"), json!([["id"]]));
        assert_eq!(steps("$[-1]"), json!([-1]));
    }

    #[test]
    fn a_broken_json_path_is_refused() {
        for path in ["$.", "$[", "$[abc]", "$x", "$..", "$['a'", "$.{{a}}"] {
            assert!(json(path).is_err(), "{path}");
        }
    }

    #[test]
    fn an_xpath_becomes_steps() {
        let found = xpath("//items/item[@id='a]b'][2]/@name").unwrap();
        assert_eq!(found.attribute.as_deref(), Some("name"));
        assert_eq!(
            Value::Array(found.steps),
            json!([[true, "items", []], [false, "item", [["@id", "a]b"], 2]]])
        );
        assert!(xpath("/a/b/text()").unwrap().attribute.is_none());
    }

    #[test]
    fn text_conditions_keep_how_to_compare() {
        let found = xpath("//a[contains(@x, 'y, z')][starts-with(., 'a')][text()='b']").unwrap();
        assert_eq!(
            found.steps[0][2],
            json!([
                ["@x", "y, z", "contains"],
                [".", "a", "starts-with"],
                ["text()", "b"]
            ])
        );
    }

    #[test]
    fn an_unsupported_xpath_is_refused() {
        for path in [
            "a/b",
            "//a[contains(@x)]",
            "//a[contains(@x, y)]",
            "//a[contains(@x,'y') and @z]",
            "//a[@x='1' and @y='2']",
            "//a[ends-with(@x,'y')]",
            "//a[.]",
            "//a[text()]",
            "count(//a)",
            "//",
            "//a[0]",
            "/@x",
        ] {
            assert!(xpath(path).is_err(), "{path}");
        }
    }
}

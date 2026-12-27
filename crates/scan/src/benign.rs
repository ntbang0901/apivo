//! Những chuỗi trông như bí mật mà không phải: chỗ để điền, giá trị ví dụ, mã định danh.

/// Đúng nguyên chữ này thì là ví dụ hoặc chỗ trống.
const WORDS: [&str; 23] = [
    "",
    "abc",
    "abc123",
    "changeme",
    "change-me",
    "change_me",
    "demo",
    "dummy",
    "example",
    "false",
    // `X-CSRF-Token: fetch` là lời xin một token mới.
    "fetch",
    "none",
    "null",
    "password",
    "placeholder",
    "redacted",
    "sample",
    "secret",
    "string",
    "test",
    "token",
    "true",
    "undefined",
];

/// Có một trong những đoạn này ở bất cứ đâu thì không phải giá trị thật.
const MARKS: [&str; 8] = [
    "example",
    "xxxx",
    "****",
    "••",
    "...",
    "…",
    "<your",
    "placeholder",
];

/// Chỗ để điền, ví dụ `your_api_key`. Có số thì là mật khẩu ai đó đặt thật, như `my-Dog-2019`.
const STARTS: [&str; 5] = ["your", "my-", "my_", "replace", "insert"];
const INSIDE: [&str; 2] = ["your_", "your-"];

pub fn is_benign(value: &str) -> bool {
    let value = value.trim();
    let lower = value.to_lowercase();
    WORDS.contains(&lower.as_str())
        || MARKS.iter().any(|mark| lower.contains(mark))
        || !lower.contains(|c: char| c.is_ascii_digit())
            && (STARTS.iter().any(|start| lower.starts_with(start))
                || INSIDE.iter().any(|mark| lower.contains(mark)))
        || is_slot(value)
        || is_filler(value)
        || is_uuid(value)
}

/// `{{biến}}`, `${VAR}`, `$VAR`, `%VAR%`, `<token>`, `{token}`, `:token`.
fn is_slot(value: &str) -> bool {
    let wrapped = |start: &str, end: &str| value.starts_with(start) && value.ends_with(end);
    let is_shell = value.strip_prefix('$').is_some_and(|name| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_uppercase() || c == '_')
    });
    let is_name = |name: &str| {
        name.starts_with(char::is_alphabetic)
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || "_-".contains(c))
    };
    let braced = value
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'));
    value.contains("{{")
        || value.contains("${")
        || wrapped("<", ">")
        || wrapped("%", "%")
        || is_shell
        || braced.is_some_and(is_name)
        || value.strip_prefix(':').is_some_and(is_name)
}

/// Một ký tự lặp lại, hay chỉ toàn ký tự dùng để che.
fn is_filler(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return true;
    };
    chars.all(|c| c == first) && value.len() > 2 || value.chars().all(|c| "xX*•.-_".contains(c))
}

pub fn is_uuid(value: &str) -> bool {
    let groups = [8, 4, 4, 4, 12];
    let mut parts = value.split('-');
    groups.iter().all(|size| {
        let part = parts.next().unwrap_or_default();
        part.len() == *size && part.bytes().all(|byte| byte.is_ascii_hexdigit())
    }) && parts.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_and_identifiers_are_not_secrets() {
        for value in [
            "",
            "  ",
            "{{token}}",
            "Bearer {{token}}",
            "${API_KEY}",
            "$API_KEY",
            "%API_KEY%",
            "<token>",
            "<your-api-key>",
            "your-api-key",
            "YOUR_TOKEN_HERE",
            "changeme",
            "xxx",
            "XXXXXXXX",
            "********",
            "sk_live_xxxxxxxxxxxx",
            "000000",
            "550e8400-e29b-41d4-a716-446655440000",
            "abc...",
            ":apiKey",
            "{token}",
            "my-api-key",
        ] {
            assert!(is_benign(value), "{value}");
        }
        for value in [
            "Tr0ub4dor&3",
            "my-Dog-2019",
            ":-)9x!",
            "{a:1}",
            "hunter2",
            "mật khẩu thật",
            "a$b$c",
            "100%",
        ] {
            assert!(!is_benign(value), "{value}");
        }
    }
}

//! Biểu thức chính quy của Java thành `RegExp` của JavaScript.

use super::script::literal;

/// Tách cờ viết đầu biểu thức của Java, như `(?i)`, mà JavaScript không nhận ở đó.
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

/// Khớp ở chỗ nào cũng được.
pub fn anywhere(pattern: &str, flags: &str) -> String {
    let (pattern, own) = split(pattern);
    build(pattern, flags, own)
}

/// Phải khớp cả chuỗi.
pub fn whole(pattern: &str) -> String {
    let (pattern, own) = split(pattern);
    build(&format!("^(?:{pattern})$"), "", own)
}

/// JavaScript báo lỗi khi một cờ ghi hai lần.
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

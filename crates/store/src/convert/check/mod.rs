//! Bảng kiểm tra được viết thành `pm.test` ở cuối script sau response, nên chạy như nhau ở app,
//! dòng lệnh và Postman.

mod path;
mod row;

use crate::{CheckDoc, ExampleDoc, compact};

pub use row::{CheckNote, describe};

const BEGIN: &str = "// s1post:checks:begin";
const ROWS: &str = "// s1post:checks:rows ";
const END: &str = "// s1post:checks:end";
const ABOUT: &str =
    "// Bảng Kiểm tra của s1post viết đoạn này. Sửa tay thì nó thành script thường.";

/// Các hàm mà đoạn sinh ra gọi tới. Chỉ hàm nào được gọi mới được chép vào script.
const RUNTIME: &str = include_str!("runtime.js");

/// Đoạn JavaScript chạy những dòng đang bật.
pub fn script(rows: &[CheckDoc], examples: &[ExampleDoc]) -> String {
    let tests: Vec<String> = rows
        .iter()
        .filter(|row| row.enabled)
        .map(|row| row::test(row, examples))
        .collect();
    let mut script = String::from(";(() => {\n");
    for test in &tests {
        script.push_str(test);
        script.push('\n');
    }
    for function in needed(&tests.join("\n")) {
        script.push_str(function);
        script.push('\n');
    }
    script.push_str("})();");
    script
}

/// Script của người dùng, rồi tới đoạn chạy bảng nếu bảng có dòng.
pub(super) fn with_checks(user: &str, rows: &[CheckDoc], examples: &[ExampleDoc]) -> String {
    if rows.is_empty() {
        return user.to_owned();
    }
    let block = block(rows, examples);
    if user.is_empty() {
        return block;
    }
    format!("{user}\n{block}")
}

fn block(rows: &[CheckDoc], examples: &[ExampleDoc]) -> String {
    // Giữ cả dòng đang tắt và khóa lạ, để nhập lại không mất gì.
    let kept = compact::to_value(&rows)
        .map(|rows| one_line(&rows.to_string()))
        .unwrap_or_default();
    let code = script(rows, examples);
    format!("{BEGIN}\n{ABOUT}\n{ROWS}{kept}\n{code}\n{END}")
}

/// Tên các test mà đoạn do bảng sinh ra trong `source` sẽ báo, mỗi tên kèm khóa của dòng.
pub fn reported(source: &str) -> Vec<(String, String)> {
    if !source.contains(BEGIN) {
        return vec![];
    }
    let kept = source
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix(ROWS));
    let rows: Vec<CheckDoc> = kept
        .and_then(|kept| serde_json::from_str(kept).ok())
        .unwrap_or_default();
    let enabled = rows.iter().filter(|row| row.enabled);
    enabled.map(|row| row::reported(row, &[])).collect()
}

/// Tách đoạn do bảng sinh ra khỏi script. `None` khi không có đoạn nào, hoặc đoạn đó đã bị sửa tay
/// hay có code viết thêm phía sau.
pub fn split(source: &str, examples: &[ExampleDoc]) -> Option<(String, Vec<CheckDoc>)> {
    let source = source.replace("\r\n", "\n");
    let start = source.rfind(BEGIN)?;
    let (user, found) = source.split_at(start);
    if !(user.is_empty() || user.ends_with('\n')) {
        return None;
    }
    let kept = found.lines().find_map(|line| line.strip_prefix(ROWS))?;
    let rows: Vec<CheckDoc> = serde_json::from_str(kept).ok()?;
    if rows.is_empty() || found.trim_end() != block(&rows, examples) {
        return None;
    }
    let user = user.strip_suffix('\n').unwrap_or(user);
    Some((user.to_owned(), rows))
}

/// Chữ JSON viết được trong một dòng JavaScript.
fn one_line(json: &str) -> String {
    json.replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
        .replace('<', "\\u003c")
}

/// Các hàm trong `runtime.js` mà `code` gọi tới, kể cả gọi gián tiếp.
fn needed(code: &str) -> Vec<&'static str> {
    let functions: Vec<(&str, &str)> = functions().collect();
    let mut wanted = vec![false; functions.len()];
    let mut pending = vec![code];
    while let Some(code) = pending.pop() {
        for (index, (name, body)) in functions.iter().enumerate() {
            if !wanted[index] && calls(code, name) {
                wanted[index] = true;
                pending.push(body);
            }
        }
    }
    let kept = functions.iter().zip(wanted).filter(|(_, wanted)| *wanted);
    kept.map(|((_, body), _)| *body).collect()
}

fn functions() -> impl Iterator<Item = (&'static str, &'static str)> {
    let starts: Vec<usize> = RUNTIME
        .match_indices("\nfunction ")
        .map(|(at, _)| at + 1)
        .collect();
    let ends = starts.clone().into_iter().skip(1).chain([RUNTIME.len()]);
    starts.into_iter().zip(ends).filter_map(|(start, end)| {
        let body = RUNTIME[start..end].trim_end();
        let name = body.strip_prefix("function ")?.split_once('(')?.0;
        Some((name, body))
    })
}

/// `code` có nhắc tới hàm `name` như một tên đứng riêng không.
fn calls(code: &str, name: &str) -> bool {
    let is_name = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
    code.match_indices(name).any(|(at, _)| {
        let ahead = &code[..at];
        // `a.name` là thuộc tính của thứ khác, còn `...name` thì vẫn là hàm này.
        let is_part = ahead.chars().next_back().is_some_and(is_name) && !ahead.ends_with("...");
        let after = code[at + name.len()..].chars().next();
        !is_part && after.is_some_and(|c| matches!(c, '(' | ')' | ','))
    })
}

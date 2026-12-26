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

/// Script có `return` ở ngoài cùng thì thoát trước khi tới bảng, đúng lúc response hỏng nên cần kiểm
/// tra nhất. Bọc lại thì bảng vẫn chạy. Mở đầu nằm cùng dòng với script, để lỗi vẫn chỉ đúng số dòng.
const GUARD: &str = "/* s1post:checks:always */ try { ";
const GUARDED: &str = "\n} finally {\n";
const GUARD_END: &str = "\n}";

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
    if returns(user) {
        return format!("{GUARD}{user}{GUARDED}{block}{GUARD_END}");
    }
    format!("{user}\n{block}")
}

/// Chỉ tìm chữ `return`, nên `return` trong một hàm cũng tính: bọc dư thì vẫn chạy như cũ.
fn returns(script: &str) -> bool {
    let is_name = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '.');
    script.match_indices("return").any(|(at, word)| {
        let before = script[..at].chars().next_back();
        let after = script[at + word.len()..].chars().next();
        !before.is_some_and(is_name) && !after.is_some_and(is_name)
    })
}

fn block(rows: &[CheckDoc], examples: &[ExampleDoc]) -> String {
    // Giữ cả dòng đang tắt và khóa lạ, để nhập lại không mất gì.
    let kept = compact::to_value(&rows)
        .map(|rows| one_line(&rows.to_string()))
        .unwrap_or_default();
    let code = script(rows, examples);
    format!("{BEGIN}\n{ABOUT}\n{ROWS}{kept}\n{code}\n{END}")
}

/// Tên các test mà đoạn do bảng sinh ra trong `source` sẽ báo, mỗi tên kèm khóa của dòng. Đoạn đã bị
/// sửa tay thì là script của người dùng, không thuộc bảng nào.
pub(super) fn reported(source: &str, examples: &[ExampleDoc]) -> Vec<(String, String)> {
    let Some((_, rows)) = split(source, examples) else {
        return vec![];
    };
    let enabled = rows.iter().filter(|row| row.enabled);
    enabled.map(|row| row::reported(row, examples)).collect()
}

/// Trong `source` có dòng nào so với ví dụ đã lưu không.
pub(super) fn needs_examples(source: &str) -> bool {
    kept_rows(source).is_some_and(|rows| rows.iter().any(|row| row.check == "example"))
}

fn kept_rows(block: &str) -> Option<Vec<CheckDoc>> {
    let kept = block.lines().rev().find_map(|line| line.strip_prefix(ROWS));
    serde_json::from_str(kept?).ok()
}

/// Tách đoạn do bảng sinh ra khỏi script. `None` khi không có đoạn nào, hoặc đoạn đó đã bị sửa tay
/// hay có code viết thêm phía sau.
pub fn split(source: &str, examples: &[ExampleDoc]) -> Option<(String, Vec<CheckDoc>)> {
    let source = source.replace("\r\n", "\n");
    let start = source.rfind(BEGIN)?;
    let (user, found) = source.split_at(start);
    let rows = kept_rows(found).filter(|rows| !rows.is_empty())?;
    let block = block(&rows, examples);
    let found = found.trim_end();
    if found == block && user.is_empty() {
        return Some((String::new(), rows));
    }
    let guarded = user
        .strip_prefix(GUARD)
        .and_then(|user| user.strip_suffix(GUARDED));
    let user = match guarded {
        Some(user) if found.strip_suffix(GUARD_END) == Some(&block) => user,
        _ if found == block => user.strip_suffix('\n')?,
        _ => return None,
    };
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

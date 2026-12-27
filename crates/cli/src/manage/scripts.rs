//! Script có chạy được ở đây không: đúng cú pháp, chỉ dùng `pm.*` có thật, không còn biểu thức của
//! SoapUI hay ReadyAPI.

use s1post_exchange::syntax_error;

const PM: [&str; 17] = [
    "info",
    "vault",
    "datasets",
    "globals",
    "environment",
    "collectionVariables",
    "iterationData",
    "variables",
    "request",
    "response",
    "cookies",
    "visualizer",
    "sendRequest",
    "execution",
    "expect",
    "require",
    "test",
];
const EXECUTION: [&str; 4] = ["setNextRequest", "runRequest", "skipRequest", "location"];

/// Một điều sai trong script, kèm dòng tính từ 1.
pub struct Wrong {
    pub line: u64,
    pub message: String,
    /// Chỗ còn chờ chuyển tay, chưa phải lỗi viết sai.
    pub pending: bool,
}

pub fn check(code: &str) -> Vec<Wrong> {
    let mut found = vec![];
    if let Some(at) = ["${=", "${#", "${__"]
        .iter()
        .filter_map(|one| code.find(one))
        .min()
    {
        found.push(Wrong {
            line: line_at(code, at),
            message: "còn biểu thức Groovy hoặc hàm của công cụ cũ".to_owned(),
            pending: true,
        });
    }
    if let Some(reason) = syntax_error(code) {
        found.push(Wrong {
            line: 1,
            message: format!("lỗi cú pháp: {reason}"),
            pending: false,
        });
    }
    let words = words(code);
    for (at, (start, word)) in words.iter().enumerate() {
        let member = |offset: usize| words.get(at + offset).map(|(_, word)| *word);
        let is_property = at > 0 && words[at - 1].1 == ".";
        if *word != "pm" || is_property || member(1) != Some(".") {
            continue;
        }
        let Some(name) = member(2) else {
            continue;
        };
        let full = if !PM.contains(&name) {
            Some(format!("pm.{name}"))
        } else if name == "execution" && member(3) == Some(".") {
            let inner = member(4).filter(|inner| !EXECUTION.contains(inner));
            inner.map(|inner| format!("pm.execution.{inner}"))
        } else {
            None
        };
        if let Some(full) = full {
            found.push(Wrong {
                line: line_at(code, *start),
                message: format!("không có {full}"),
                pending: false,
            });
        }
    }
    found
}

fn line_at(code: &str, at: usize) -> u64 {
    let before = &code.as_bytes()[..at];
    before.iter().filter(|byte| **byte == b'\n').count() as u64 + 1
}

/// Các tên và dấu chấm, bỏ qua chữ trong chuỗi và chú thích.
fn words(code: &str) -> Vec<(usize, &str)> {
    let bytes = code.as_bytes();
    let is_name =
        |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || byte >= 0x80;
    let skip_to = |from: usize, end: &str| {
        code[from..]
            .find(end)
            .map_or(code.len(), |at| from + at + end.len())
    };
    let mut found = vec![];
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        let next = bytes.get(at + 1).copied();
        if byte == b'/' && next == Some(b'/') {
            at = skip_to(at, "\n");
        } else if byte == b'/' && next == Some(b'*') {
            at = skip_to(at + 2, "*/");
        } else if matches!(byte, b'"' | b'\'' | b'`') {
            let mut end = at + 1;
            while end < bytes.len() && bytes[end] != byte {
                end += if bytes[end] == b'\\' { 2 } else { 1 };
            }
            at = end + 1;
        } else if is_name(byte) {
            let start = at;
            while at < bytes.len() && is_name(bytes[at]) {
                at += 1;
            }
            found.push((start, &code[start..at]));
        } else {
            if byte == b'.' {
                found.push((at, "."));
            }
            at += 1;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(code: &str) -> Vec<(u64, String)> {
        check(code)
            .into_iter()
            .map(|one| (one.line, one.message))
            .collect()
    }

    #[test]
    fn only_members_that_exist_pass() {
        let good = "pm.test('pm.khong', () => {});\n// pm.sai\n/* pm.sai */ a.pm.x; pm.execution.skipRequest();\nconst s = `pm.sai`;";
        assert_eq!(said(good), []);
        assert_eq!(
            said("\npm.environmnt.get('a')"),
            [(2, "không có pm.environmnt".to_owned())]
        );
        assert_eq!(
            said("pm.execution.stop()"),
            [(1, "không có pm.execution.stop".to_owned())]
        );
        assert_eq!(said("tiếng.pm; pm\n  .globals.get('a')"), []);
    }

    #[test]
    fn broken_and_old_scripts_are_reported() {
        let old = said("var a = 1;\nvar b = '${=1+1}';");
        assert_eq!(old[0].0, 2);
        assert!(
            said("if (")
                .iter()
                .any(|(_, message)| message.starts_with("lỗi cú pháp"))
        );
    }
}

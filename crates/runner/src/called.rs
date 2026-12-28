//! Những request mà script gọi bằng `pm.execution.runRequest` với tên viết sẵn. Tên chỉ biết lúc chạy
//! thì không đoán.

const CALL: &str = "pm.execution.runRequest";

/// ID hay tên ghi trong từng lời gọi, theo thứ tự gặp. Lời gọi nằm trong chú thích hay trong chuỗi
/// không tính.
pub(crate) fn called_by(script: &str) -> Vec<&str> {
    let mut found = vec![];
    let mut at = 0;
    // Ký tự trước có thuộc về một tên không, để `xpm.execution` không bị nhận nhầm.
    let mut in_word = false;
    while let Some(next) = script[at..].chars().next() {
        let rest = &script[at..];
        let skipped = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            rest.find("*/").map_or(rest.len(), |end| end + 2)
        } else if let Some((_, length)) = literal(rest) {
            length
        } else if !in_word && rest.starts_with(CALL) {
            let after = rest[CALL.len()..].trim_start();
            let argument = after.strip_prefix('(').map(str::trim_start);
            let name = argument.and_then(literal).map(|(name, _)| name);
            found.extend(name.filter(|name| !name.contains("${")));
            CALL.len()
        } else {
            next.len_utf8()
        };
        in_word = skipped == next.len_utf8() && (next.is_alphanumeric() || "_$.".contains(next));
        at += skipped;
    }
    found
}

/// Chuỗi trong nháy đứng ở đầu `text` và số byte nó chiếm. Chuỗi nháy đơn, nháy kép không đóng thì
/// hết ở cuối dòng, để một dấu nháy lạc trong biểu thức chính quy không che cả phần còn lại.
fn literal(text: &str) -> Option<(&str, usize)> {
    let quote = text
        .chars()
        .next()
        .filter(|c| matches!(c, '\'' | '"' | '`'))?;
    let mut letters = text.char_indices().skip(1);
    while let Some((at, letter)) = letters.next() {
        if letter == '\\' {
            letters.next();
        } else if letter == quote {
            return Some((&text[1..at], at + 1));
        } else if letter == '\n' && quote != '`' {
            return Some((&text[1..at], at));
        }
    }
    Some((&text[1..], text.len()))
}

#[cfg(test)]
mod tests {
    use super::called_by;

    #[test]
    fn literal_names_and_ids_are_found() {
        let script = "const a = await pm.execution.runRequest('Sign in');\n\
                      await pm.execution.runRequest (\n  \"9f2c\", { variables: {} });\n\
                      if (x) pm.execution.runRequest(`Đăng nhập`)";
        assert_eq!(called_by(script), ["Sign in", "9f2c", "Đăng nhập"]);
    }

    #[test]
    fn calls_that_never_happen_or_cannot_be_read_are_left_out() {
        for script in [
            "// pm.execution.runRequest('a')",
            "/* pm.execution.runRequest('a') */",
            "log(\"pm.execution.runRequest('a')\")",
            "log(`run pm.execution.runRequest('a')`)",
            "pm.execution.runRequest(name)",
            "pm.execution.runRequest(`Sign ${in}`)",
            "xpm.execution.runRequest('a')",
            "pm.execution.runRequest(",
        ] {
            assert!(called_by(script).is_empty(), "{script}");
        }
    }

    #[test]
    fn a_stray_quote_does_not_hide_the_lines_below() {
        let script = "const q = /'/g;\nawait pm.execution.runRequest('a');";
        assert_eq!(called_by(script), ["a"]);
    }
}

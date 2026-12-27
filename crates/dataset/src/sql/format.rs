use sqlformat::{FormatOptions, Indent, QueryParams};

use super::scan::{Dialect, TokenKind, scan};

/// Xuống dòng và thụt lề cho dễ đọc. Thư viện làm hỏng `{{x}}` và `?`, nên đổi chúng thành tên tạm
/// trước rồi trả lại sau.
pub fn format(sql: &str) -> String {
    let mut kept: Vec<&str> = vec![];
    let mut masked = String::new();
    for token in scan(sql, Dialect::Sqlite) {
        let text = &sql[token.start..token.end];
        if matches!(token.kind, TokenKind::Variable | TokenKind::Placeholder) {
            masked.push_str(&format!("s1post_{}_", kept.len()));
            kept.push(text);
        } else {
            masked.push_str(text);
        }
    }
    let options = FormatOptions {
        indent: Indent::Spaces(2),
        ..FormatOptions::default()
    };
    let mut laid_out = sqlformat::format(&masked, &QueryParams::None, &options);
    for (at, text) in kept.iter().enumerate().rev() {
        laid_out = laid_out.replace(&format!("s1post_{at}_"), text);
    }
    laid_out
}

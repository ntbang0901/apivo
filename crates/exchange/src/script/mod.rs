//! Đổi script của app khác sang `pm.*`. Chỉ đổi tên đứng trong code: chuỗi, chú thích và tên người dùng
//! tự khai báo giữ nguyên. Chỗ nào không đổi được thì script vẫn giữ, kèm lời chú chỉ dòng.

mod assert;
mod lexer;
mod modules;
mod rewrite;
mod scope;
mod tables;

pub(crate) use lexer::{Kind, Token, tokens};

use s1post_core::APP_NAME;
use s1post_store::Scripts;

use crate::Bundle;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Dialect {
    Insomnia,
    Bruno,
    Hoppscotch,
    Thunder,
    JetBrains,
}

#[derive(Debug)]
pub(crate) struct Translated {
    pub code: String,
    /// Dòng tính từ 1 và tên còn sót của app cũ.
    pub left: Vec<(usize, String)>,
}

pub(crate) fn translate(source: &str, dialect: Dialect) -> Translated {
    let mut translated = rewrite::rewrite(source, dialect);
    translated.code = rewrite::with_helpers(source, translated.code);
    translated
}

/// Dịch một biểu thức sẽ được đặt vào giữa script khác, nên chưa kèm hàm trợ giúp.
pub(crate) fn translate_expression(source: &str, dialect: Dialect) -> Translated {
    let mut translated = rewrite::rewrite(source, dialect);
    translated.code = translated.code.trim_end_matches(';').to_owned();
    translated
}

pub(crate) use assert::check;
pub(crate) use rewrite::with_helpers;

/// Dịch cả hai script của một phần tử và ghi lại những gì còn sót.
pub(crate) fn translate_scripts(
    scripts: &mut Scripts,
    dialect: Dialect,
    place: &str,
    bundle: &mut Bundle,
) {
    for (when, script) in [
        ("trước khi gửi", &mut scripts.before_request),
        ("sau khi nhận", &mut scripts.after_response),
    ] {
        if script.trim().is_empty() {
            script.clear();
            continue;
        }
        let translated = translate(script, dialect);
        *script = translated.code;
        if !translated.left.is_empty() {
            let left: Vec<String> = translated
                .left
                .iter()
                .map(|(line, name)| format!("{name} (dòng {line})"))
                .collect();
            bundle.note(
                place,
                format!(
                    "script {when} còn dùng {} mà {APP_NAME} chưa có. Script được giữ nguyên chỗ đó, hãy \
                     sửa tay",
                    left.join(", ")
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests;

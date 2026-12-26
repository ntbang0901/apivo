//! `require` một thư viện mà script của s1post không có thì hỏng lúc chạy, nên phải báo ngay khi nhập.

use super::{Kind, scope::Code};

/// Những tên `require` được: thư viện kèm theo, module của Node mà phần ruột làm lại.
const AVAILABLE: [&str; 26] = [
    "ajv",
    "assert",
    "atob",
    "backbone",
    "btoa",
    "buffer",
    "chai",
    "cheerio",
    "crypto-js",
    "csv-parse/lib/sync",
    "events",
    "json",
    "lodash",
    "moment",
    "path",
    "postman-collection",
    "punycode",
    "querystring",
    "stream",
    "string_decoder",
    "timers",
    "tv4",
    "url",
    "util",
    "uuid",
    "xml2js",
];

/// Dòng tính từ 1 và lời gọi `require` không chạy được. Tên ghép lúc chạy thì không biết trước.
pub(super) fn missing(code: &Code) -> Vec<(usize, String)> {
    let calls = (0..code.tokens.len()).filter(|at| {
        code.text(*at) == "require"
            && code.text(at + 1) == "("
            && !(*at > 0 && matches!(code.text(at - 1), "." | "?."))
    });
    calls
        .filter_map(|at| {
            let literal = code
                .tokens
                .get(at + 2)
                .filter(|one| one.kind == Kind::Literal)?;
            let written = &code.source[literal.at.clone()];
            let quote = written.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            let name = written.strip_prefix(quote)?.strip_suffix(quote)?;
            if AVAILABLE.contains(&name) || name.starts_with("crypto-js/") {
                return None;
            }
            let line = code.source[..literal.at.start].matches('\n').count() + 1;
            Some((line, format!("require('{name}')")))
        })
        .collect()
}

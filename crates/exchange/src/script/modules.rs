//! A `require` of a library s1post scripts lack fails at run time, so report it when importing.

use super::{Kind, scope::Code};

/// Names `require` accepts: bundled libraries and the Node modules the engine reimplements.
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

/// Line counted from 1 and the `require` call that cannot run. A name built at run time cannot be known.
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

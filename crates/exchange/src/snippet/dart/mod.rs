pub(super) mod dio;
pub(super) mod http;

use super::{
    code::Code,
    quote::dart as text,
    request::{Login, SnippetRequest},
};

fn imports(names: &[&str], code: &mut Code) {
    for name in names {
        code.line(format!("import {name};"));
    }
    code.blank();
}

fn basic(login: &Login) -> String {
    format!(
        "'Basic ' + base64Encode(utf8.encode({}))",
        text(&login.pair())
    )
}

fn headers(request: &SnippetRequest) -> Vec<String> {
    let mut rows: Vec<_> = request
        .headers
        .iter()
        .map(|(name, value)| format!("{}: {}", text(name), text(value)))
        .collect();
    let login = request.login.as_ref();
    rows.extend(login.map(|login| format!("'Authorization': {}", basic(login))));
    rows
}

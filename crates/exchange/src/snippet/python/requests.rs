use super::{super::*, encoded, file_rows, latin, seconds, text};
use crate::snippet::option::{FOLLOW, INDENT_4, SPACES, TIMEOUT, TRIM};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "python-requests",
    language: "Python",
    library: "Requests",
    highlight: "python",
    options: &[SPACES, INDENT_4, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic", "digest"],
    lacks: &[Gap::Http2],
    types_forms: true,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    code.line("import requests");
    if request.login("digest").is_some() {
        code.line("from requests.auth import HTTPDigestAuth");
    }
    code.blank();
    let mut rows = vec![text(&request.method), text(&request.url)];
    code.nest(|code| {
        let pair = |(name, value): &(String, String)| format!("{}: {}", text(name), latin(value));
        let headers: Vec<_> = request.headers.iter().map(pair).collect();
        if !headers.is_empty() {
            rows.push(format!("headers={}", code.list("{", &headers, "}")));
        }
        rows.extend(body(request, code));
    });
    if let Some(login) = &request.login {
        let user = latin(&login.user());
        let password = latin(login.password());
        rows.push(match login.kind.as_str() {
            "digest" => format!("auth=HTTPDigestAuth({user}, {password})"),
            _ => format!("auth=({user}, {password})"),
        });
    }
    if !request.follow_redirects {
        rows.push("allow_redirects=False".to_owned());
    }
    if request.timeout_ms > 0 {
        rows.push(format!("timeout={}", seconds(request.timeout_ms)));
    }
    if !request.verify_tls {
        rows.push("verify=False".to_owned());
    }
    code.line(format!(
        "response = requests.request{}",
        code.list("(", &rows, ")")
    ));
    code.line("print(response.text)");
}

fn body(request: &SnippetRequest, code: &Code) -> Option<String> {
    Some(match &request.body {
        SnippetBody::None => return None,
        SnippetBody::Text(body) => format!("data={}", encoded(body, code)),
        SnippetBody::File(path) => format!("data=open({}, 'rb')", text(path)),
        SnippetBody::Form(fields) => {
            let field =
                |(name, value): &(String, String)| format!("({}, {})", text(name), text(value));
            let fields: Vec<_> = fields.iter().map(field).collect();
            format!("data={}", code.list("[", &fields, "]"))
        }
        SnippetBody::Multipart(parts) => {
            format!("files={}", code.list("[", &file_rows(parts), "]"))
        }
    })
}

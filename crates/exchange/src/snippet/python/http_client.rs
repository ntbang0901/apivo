use super::{super::*, encoded, latin, seconds, text};
use crate::snippet::{
    form::{self, Segment},
    http::split_url,
    option::{INDENT_4, SPACES, TIMEOUT, TRIM},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "python-http-client",
    language: "Python",
    library: "http.client",
    highlight: "python",
    options: &[SPACES, INDENT_4, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::Redirects, Gap::Http2],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    if request.login.is_some() {
        code.line("import base64");
    }
    code.line("import http.client");
    if !request.verify_tls {
        code.line("import ssl");
    }
    code.blank();
    let (scheme, host, target) = split_url(&request.url);
    let kind = if scheme == "http" { "HTTP" } else { "HTTPS" };
    let mut settings = vec![text(host)];
    if request.timeout_ms > 0 {
        settings.push(format!("timeout={}", seconds(request.timeout_ms)));
    }
    if !request.verify_tls && kind == "HTTPS" {
        settings.push("context=ssl._create_unverified_context()".to_owned());
    }
    code.line(format!(
        "connection = http.client.{kind}Connection({})",
        settings.join(", ")
    ));
    let mut form_type = None;
    let body = match &request.body {
        SnippetBody::None => None,
        SnippetBody::Text(body) => Some(encoded(body, code)),
        SnippetBody::Form(fields) => Some(encoded(&form::encoded(fields), code)),
        SnippetBody::File(path) => Some(format!("open({}, 'rb').read()", text(path))),
        SnippetBody::Multipart(parts) => {
            let form = form::multipart(parts);
            form_type = Some(form.content_type);
            let mut pieces = vec![];
            code.nest(|code| {
                pieces.extend(form.segments.iter().map(|segment| match segment {
                    Segment::Text(value) => encoded(value, code),
                    Segment::File(path) => format!("open({}, 'rb').read()", text(path)),
                }));
            });
            Some(format!("b''.join({})", code.list("[", &pieces, "]")))
        }
    };
    let mut arguments = vec![text(&request.method), text(&target)];
    if let Some(body) = body {
        code.line(format!("body = {body}"));
        arguments.push("body".to_owned());
    }
    let headers = headers(request, form_type.as_deref());
    if !headers.is_empty() {
        code.line(format!("headers = {}", code.list("{", &headers, "}")));
        arguments.push("headers=headers".to_owned());
    }
    code.line(format!("connection.request({})", arguments.join(", ")));
    code.line("response = connection.getresponse()");
    code.line("print(response.read().decode())");
}

fn headers(request: &SnippetRequest, form_type: Option<&str>) -> Vec<String> {
    let pair = |name: &str, value: &str| format!("{}: {}", text(name), latin(value));
    let mut rows: Vec<_> = request
        .headers
        .iter()
        .map(|(name, value)| pair(name, value))
        .collect();
    rows.extend(form_type.map(|kind| pair("Content-Type", kind)));
    if let Some(login) = &request.login {
        let pair = text(&login.pair());
        rows.push(format!(
            "'Authorization': 'Basic ' + base64.b64encode({pair}.encode()).decode()"
        ));
    }
    rows
}

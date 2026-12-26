use super::{super::*, auth, require};
use crate::snippet::{
    javascript::{Place, body, headers},
    option::{FOLLOW, INDENT_2, SPACES, TIMEOUT, TRIM},
    quote::js,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "node-request",
    language: "Node.js",
    library: "request",
    highlight: "javascript",
    options: &[SPACES, INDENT_2, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic", "digest"],
    lacks: &[Gap::HeaderLetters, Gap::Http2],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    require("request", code);
    if request.has_files() {
        require("fs", code);
    }
    code.blank();
    let rows = rows(request, code);
    let options = code.list("{", &rows, "}");
    code.block(
        format!("request({options}, (error, response, body) => {{"),
        "});",
        |code| {
            code.line("if (error) throw error;");
            code.line("console.log(body);");
        },
    );
}

fn rows(request: &SnippetRequest, code: &mut Code) -> Vec<String> {
    let mut rows = vec![
        format!("method: {}", js(&request.method)),
        format!("url: {}", js(&request.url)),
    ];
    let mut plain = request.clone();
    let login = plain.login.take();
    rows.extend(login.map(|login| format!("auth: {}", auth(&login))));
    code.nest(|code| {
        let headers = headers(&plain, Place::Node);
        if !headers.is_empty() {
            rows.push(format!("headers: {}", code.list("{", &headers, "}")));
        }
        match &request.body {
            SnippetBody::Multipart(parts) => {
                let mut fields = vec![];
                code.nest(|code| fields = form_fields(parts, code));
                rows.push(format!("formData: {}", code.list("{", &fields, "}")));
            }
            SnippetBody::Form(_) => {
                let body = body(request, Place::Node, code).unwrap_or_default();
                rows.push(format!("body: {body}.toString()"));
            }
            _ => rows.extend(body(request, Place::Node, code).map(|body| format!("body: {body}"))),
        }
    });
    if !request.follow_redirects {
        rows.push("followRedirect: false".to_owned());
    }
    if request.timeout_ms > 0 {
        rows.push(format!("timeout: {}", request.timeout_ms));
    }
    if !request.verify_tls {
        rows.push("strictSSL: false".to_owned());
    }
    rows
}

/// Mỗi tên một mục, các phần trùng tên nằm chung một mảng.
fn form_fields(parts: &[SnippetPart], code: &Code) -> Vec<String> {
    let mut fields: Vec<(&str, Vec<String>)> = vec![];
    for part in parts {
        let value = form_value(part);
        match fields.iter_mut().find(|(name, _)| *name == part.name) {
            Some((_, values)) => values.push(value),
            None => fields.push((&part.name, vec![value])),
        }
    }
    let row = |(name, values): (&str, Vec<String>)| match values.as_slice() {
        [only] => format!("{}: {only}", js(name)),
        many => format!("{}: {}", js(name), code.list("[", many, "]")),
    };
    fields.into_iter().map(row).collect()
}

fn form_value(part: &SnippetPart) -> String {
    let kind = part.content_type.as_deref();
    let kind = kind.map(|kind| format!("contentType: {}", js(kind)));
    match &part.content {
        PartContent::Text(value) => match kind {
            Some(kind) => format!("{{ value: {}, options: {{ {kind} }} }}", js(value)),
            None => js(value),
        },
        PartContent::File { path, name, .. } => {
            let mut options = vec![format!("filename: {}", js(name))];
            options.extend(kind);
            format!(
                "{{ value: fs.createReadStream({}), options: {{ {} }} }}",
                js(path),
                options.join(", ")
            )
        }
    }
}

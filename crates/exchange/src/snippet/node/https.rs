use super::{super::*, require};
use crate::snippet::{
    form::{self, Segment},
    javascript::{Place, headers},
    option::{INDENT_2, SPACES, TIMEOUT, TRIM},
    quote::{by_line, js, js_text},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "node-https",
    language: "Node.js",
    library: "http, https",
    highlight: "javascript",
    options: &[SPACES, INDENT_2, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::HeaderLetters, Gap::Redirects, Gap::Http2],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    let module = if request.url.starts_with("http://") {
        "http"
    } else {
        "https"
    };
    require(module, code);
    if request.has_files() {
        require("fs", code);
    }
    code.blank();
    let form = match &request.body {
        SnippetBody::Multipart(parts) => Some(form::multipart(parts)),
        _ => None,
    };
    let rows = rows(request, form.as_ref().map(|form| &*form.content_type), code);
    let options = code.list("{", &rows, "}");
    let url = js(&request.url);
    code.block(
        format!("const request = {module}.request({url}, {options}, (response) => {{"),
        "});",
        |code| {
            code.line("const chunks = [];");
            code.line("response.on('data', (chunk) => chunks.push(chunk));");
            code.line("response.on('end', () => console.log(Buffer.concat(chunks).toString()));");
        },
    );
    code.line("request.on('error', console.error);");
    let body = match &request.body {
        SnippetBody::None => String::new(),
        SnippetBody::Text(text) => js_text(text),
        SnippetBody::Form(fields) => js(&form::encoded(fields)),
        SnippetBody::File(path) => format!("fs.readFileSync({})", js(path)),
        SnippetBody::Multipart(_) => {
            let segments = form.map(|form| form.segments).unwrap_or_default();
            let mut pieces = vec![];
            code.nest(|code| {
                pieces.extend(segments.iter().map(|segment| match segment {
                    Segment::Text(text) => {
                        format!("Buffer.from({})", code.hang(&by_line(text, js), " +"))
                    }
                    Segment::File(path) => format!("fs.readFileSync({})", js(path)),
                }));
            });
            format!("Buffer.concat({})", code.list("[", &pieces, "]"))
        }
    };
    code.line(format!("request.end({body});"));
}

fn rows(request: &SnippetRequest, form_type: Option<&str>, code: &mut Code) -> Vec<String> {
    let mut rows = vec![format!("method: {}", js(&request.method))];
    let mut plain = request.clone();
    if let Some(login) = plain.login.take() {
        rows.push(format!("auth: {}", js(&login.pair())));
    }
    code.nest(|code| {
        let mut headers = headers(&plain, Place::Node);
        headers.extend(form_type.map(|kind| format!("'Content-Type': {}", js(kind))));
        if !headers.is_empty() {
            rows.push(format!("headers: {}", code.list("{", &headers, "}")));
        }
    });
    if request.timeout_ms > 0 {
        rows.push(format!(
            "signal: AbortSignal.timeout({})",
            request.timeout_ms
        ));
    }
    if !request.verify_tls {
        rows.push("rejectUnauthorized: false".to_owned());
    }
    rows
}

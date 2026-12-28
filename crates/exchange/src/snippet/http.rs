use super::{
    form::{self, Segment},
    option::TRIM,
    *,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "http",
    language: "HTTP",
    library: "HTTP/1.1",
    highlight: "http",
    options: &[TRIM],
    logins: &[],
    lacks: &[],
    types_forms: false,
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    let (_, host, target) = split_url(&request.url);
    code.line(format!("{} {target} HTTP/1.1", request.method));
    if request.header("host").is_none() {
        code.line(format!("Host: {host}"));
    }
    for (name, value) in &request.headers {
        code.line(format!("{name}: {value}").trim_end());
    }
    let sized = |text: &str, code: &mut Code| {
        // With variables left in the text the real length is unknown.
        if !text.contains("{{") {
            code.line(format!("Content-Length: {}", text.len()));
        }
        code.blank();
        code.line(text);
    };
    match &request.body {
        SnippetBody::None => {}
        SnippetBody::Text(text) => sized(text, code),
        SnippetBody::Form(fields) => sized(&form::encoded(fields), code),
        SnippetBody::Multipart(parts) => {
            let form = form::multipart(parts);
            code.line(format!("Content-Type: {}", form.content_type));
            code.blank();
            for segment in &form.segments {
                match segment {
                    Segment::Text(text) => {
                        let text = text.replace("\r\n", "\n");
                        let text = text.strip_prefix('\n').unwrap_or(&text);
                        code.line(text.strip_suffix('\n').unwrap_or(text));
                    }
                    Segment::File(path) => code.line(format!("< {path}")),
                }
            }
        }
        SnippetBody::File(path) => {
            code.blank();
            code.line(format!("< {path}"));
        }
    }
}

/// Scheme, host with port, and the rest of the URL.
pub(super) fn split_url(url: &str) -> (&str, &str, String) {
    let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (host, target) = rest.split_at(end);
    let target = if target.starts_with('/') {
        target.to_owned()
    } else {
        format!("/{target}")
    };
    (scheme, host, target)
}

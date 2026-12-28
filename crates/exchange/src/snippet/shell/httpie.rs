use super::{super::*, Command, LONG_FLAGS, MULTI_LINE, QUOTES};
use crate::snippet::{
    form,
    option::{FOLLOW, INDENT_2, SPACES, TIMEOUT, TRIM},
    request::FORM,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "httpie",
    language: "Shell",
    library: "HTTPie",
    highlight: "shell",
    options: &[
        MULTI_LINE, LONG_FLAGS, QUOTES, SPACES, INDENT_2, FOLLOW, TIMEOUT, TRIM,
    ],
    logins: &["basic", "digest"],
    lacks: &[Gap::Http2, Gap::PartDetails],
    types_forms: false,
    joins_headers: false,
    write,
};

/// Characters HTTPie uses to separate a name from a value.
const SEPARATORS: [char; 4] = [':', '=', '@', ';'];

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    let mut http = Command::new("http", chosen);
    // If any field cannot be written for HTTPie, send the whole form already encoded.
    let fields = match &request.body {
        SnippetBody::Form(fields) if fields.iter().all(is_expressible) => Some(fields),
        _ => None,
    };
    // In scripts or CI HTTPie takes stdin as the body, so the command fails or hangs.
    http.head(http.flag("--ignore-stdin", "-I"));
    if request.follow_redirects {
        http.head(http.flag("--follow", "-F"));
    }
    match &request.body {
        SnippetBody::Form(_) if fields.is_some() => http.head(http.flag("--form", "-f")),
        SnippetBody::Multipart(_) => http.head("--multipart"),
        _ => {}
    }
    http.head(&http.word(&request.method));
    http.head(&http.quote(&request.url));
    if let Some(login) = &request.login {
        if login.is("digest") {
            http.push(http.flag("--auth-type=digest", "-A digest"));
        }
        http.option("--auth", "-a", &login.pair());
    }
    if request.timeout_ms > 0 {
        http.push(format!("--timeout={}", request.timeout_seconds()));
    }
    if !request.verify_tls {
        http.push("--verify=no");
    }
    match &request.body {
        SnippetBody::Text(text) => http.joined("--raw", text),
        SnippetBody::Form(raw) if fields.is_none() => http.joined("--raw", &form::encoded(raw)),
        _ => {}
    }
    for (name, value) in &request.headers {
        let is_known = name.eq_ignore_ascii_case("content-type") && value == FORM;
        if fields.is_some() && is_known {
            continue;
        }
        let item = if value.is_empty() {
            format!("{name};")
        } else {
            format!("{name}:{}", escaped_start(value))
        };
        http.push(http.quote(&item));
    }
    let is_plain = matches!(request.body, SnippetBody::Text(_) | SnippetBody::File(_));
    if is_plain && request.header("content-type").is_none() {
        // HTTPie treats every body as JSON unless told otherwise.
        http.push(http.quote("Content-Type:"));
    }
    match &request.body {
        SnippetBody::Form(_) => {
            for (name, value) in fields.into_iter().flatten() {
                http.push(http.quote(&field(name, value)));
            }
        }
        SnippetBody::Multipart(parts) => {
            for one in parts {
                http.push(http.quote(&part(one)));
            }
        }
        SnippetBody::File(path) => http.push(http.quote(&format!("@{path}"))),
        _ => {}
    }
    http.write(chosen, code);
}

/// HTTPie drops a backslash right before a separator character, and there is no way to write one. It rejects a field
/// without a name.
fn is_expressible((name, value): &(String, String)) -> bool {
    let loses = |text: &str| SEPARATORS.iter().any(|c| text.contains(&format!("\\{c}")));
    !name.is_empty() && !loses(name) && !loses(value)
}

fn field(name: &str, value: &str) -> String {
    format!("{}={}", escaped_name(name), escaped_start(value))
}

fn part(part: &SnippetPart) -> String {
    match &part.content {
        PartContent::Text(text) => field(&part.name, text),
        PartContent::File { path, .. } => {
            let kind = part.content_type.as_deref().unwrap_or_default();
            format!("{}@{path};type={kind}", escaped_name(&part.name))
        }
    }
}

fn escaped_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if SEPARATORS.contains(&c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A value starting with a separator character would merge with the separator before it into another meaning.
fn escaped_start(value: &str) -> String {
    if value.starts_with(SEPARATORS) {
        format!("\\{value}")
    } else {
        value.to_owned()
    }
}

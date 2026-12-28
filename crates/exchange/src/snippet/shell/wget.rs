use super::{super::*, Command, LONG_FLAGS, MULTI_LINE, QUOTES};
use crate::snippet::{
    form::{self, Segment},
    option::{FOLLOW, INDENT_2, SPACES, TIMEOUT, TRIM},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "wget",
    language: "Shell",
    library: "wget",
    highlight: "shell",
    options: &[
        MULTI_LINE, LONG_FLAGS, QUOTES, SPACES, INDENT_2, FOLLOW, TIMEOUT, TRIM,
    ],
    logins: &["basic", "digest", "ntlm"],
    lacks: &[Gap::FormFiles, Gap::Http2],
    types_forms: true,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    let mut wget = Command::new("wget", chosen);
    wget.head(wget.flag("--quiet --output-document=-", "-qO-"));
    wget.head("--content-on-error");
    if !request.is("GET") || request.has_body() {
        wget.push(format!("--method={}", wget.word(&request.method)));
    }
    if let Some(login) = &request.login {
        wget.joined("--user", &login.user());
        wget.joined("--password", login.password());
        if login.is("basic") {
            // Send on the first attempt, without waiting for the server to refuse.
            wget.push("--auth-no-challenge");
        }
    }
    for (name, value) in &request.headers {
        wget.joined("--header", &format!("{name}: {value}"));
    }
    match &request.body {
        SnippetBody::None => {}
        SnippetBody::Text(text) => wget.joined("--body-data", text),
        SnippetBody::Form(fields) => wget.joined("--body-data", &form::encoded(fields)),
        SnippetBody::Multipart(parts) => {
            let texts = parts.iter().filter(|part| !part.is_file());
            let form = form::multipart(&texts.cloned().collect::<Vec<_>>());
            wget.joined("--header", &format!("Content-Type: {}", form.content_type));
            for segment in &form.segments {
                if let Segment::Text(text) = segment {
                    wget.joined("--body-data", text);
                }
            }
        }
        SnippetBody::File(path) => wget.joined("--body-file", path),
    }
    if !request.follow_redirects {
        wget.push("--max-redirect=0");
    }
    if request.timeout_ms > 0 {
        wget.push(format!("--timeout={}", request.timeout_seconds()));
    }
    if !request.verify_tls {
        wget.push("--no-check-certificate");
    }
    wget.push(wget.quote(&request.url));
    wget.write(chosen, code);
}

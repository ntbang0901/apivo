use super::{super::*, headers, seconds, text};
use crate::snippet::{
    form,
    option::{FOLLOW, INDENT_2, SPACES, TIMEOUT, TRIM},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "r-httr",
    language: "R",
    library: "httr",
    highlight: "r",
    options: &[SPACES, INDENT_2, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic", "digest", "ntlm"],
    lacks: &[Gap::EmptyHeader],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    code.line("library(httr)");
    code.blank();
    let mut rows = vec![text(&request.method), text(&request.url)];
    code.nest(|code| {
        let headers = headers(request);
        if !headers.is_empty() {
            rows.push(format!(
                "add_headers(.headers = {})",
                code.list("c(", &headers, ")")
            ));
        }
        match &request.body {
            SnippetBody::None => {}
            SnippetBody::Text(body) => rows.push(format!("body = {}", text(body))),
            SnippetBody::Form(fields) => {
                rows.push(format!("body = {}", text(&form::encoded(fields))));
            }
            SnippetBody::File(path) => rows.push(format!("body = upload_file({})", text(path))),
            SnippetBody::Multipart(parts) => {
                let parts: Vec<_> = parts.iter().map(part).collect();
                rows.push(format!("body = {}", code.list("list(", &parts, ")")));
                rows.push("encode = \"multipart\"".to_owned());
            }
        }
    });
    if let Some(login) = &request.login {
        let (user, password) = (text(&login.user()), text(login.password()));
        rows.push(format!(
            "authenticate({user}, {password}, {})",
            text(&login.kind)
        ));
    }
    if !request.follow_redirects {
        rows.push("config(followlocation = 0L)".to_owned());
    }
    if request.timeout_ms > 0 {
        rows.push(format!("timeout({})", seconds(request.timeout_ms)));
    }
    if !request.verify_tls {
        rows.push("config(ssl_verifypeer = 0L, ssl_verifyhost = 0L)".to_owned());
    }
    if request.http2 {
        // 4 là CURL_HTTP_VERSION_2TLS.
        rows.push("config(http_version = 4)".to_owned());
    }
    code.line(format!("response <- VERB{}", code.list("(", &rows, ")")));
    code.line("cat(content(response, \"text\", encoding = \"UTF-8\"))");
}

fn part(part: &SnippetPart) -> String {
    let kind = part.content_type.as_deref();
    let kind = kind.map_or(String::new(), |kind| format!(", type = {}", text(kind)));
    let value = match &part.content {
        PartContent::Text(value) if kind.is_empty() => text(value),
        PartContent::Text(value) => format!("curl::form_data({}{kind})", text(value)),
        PartContent::File { path, name, .. } => {
            format!(
                "curl::form_file({}{kind}, name = {})",
                text(path),
                text(name)
            )
        }
    };
    format!("{} = {value}", text(&part.name))
}

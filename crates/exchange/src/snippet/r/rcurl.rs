use super::{super::*, headers, text};
use crate::snippet::{
    form,
    option::{FOLLOW, INDENT_2, SPACES, TIMEOUT, TRIM},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "r-rcurl",
    language: "R",
    library: "RCurl",
    highlight: "r",
    options: &[SPACES, INDENT_2, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic", "digest", "ntlm"],
    lacks: &[Gap::Http2, Gap::PartDetails, Gap::EmptyHeader],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    code.line("library(RCurl)");
    code.blank();
    let mut rows = vec![];
    if let SnippetBody::File(path) = &request.body {
        let path = text(path);
        code.line(format!(
            "body <- readBin({path}, \"raw\", file.size({path}))"
        ));
        rows.push("postfields = body".to_owned());
        rows.push("postfieldsize = length(body)".to_owned());
    }
    code.nest(|code| options(request, code, &mut rows));
    let url = text(&request.url);
    match &request.body {
        SnippetBody::Multipart(parts) => {
            let parts: Vec<_> = parts.iter().map(part).collect();
            let mut arguments = vec![url];
            code.nest(|code| {
                arguments.push(format!(".params = {}", code.list("list(", &parts, ")")));
                arguments.push("style = \"HTTPPOST\"".to_owned());
                arguments.push(format!(".opts = {}", code.list("list(", &rows, ")")));
            });
            let call = code.list("postForm(", &arguments, ")");
            code.line(format!("response <- {call}"));
        }
        body => {
            let mut arguments = vec![url];
            match body {
                SnippetBody::Text(body) => arguments.push(format!("postfields = {}", text(body))),
                SnippetBody::Form(fields) => {
                    let body = text(&form::encoded(fields));
                    arguments.push(format!("postfields = {body}"));
                }
                _ => {}
            }
            arguments.extend(rows);
            arguments.push(".encoding = \"UTF-8\"".to_owned());
            code.line(format!(
                "response <- {}",
                code.list("getURL(", &arguments, ")")
            ));
        }
    }
    code.line("cat(response)");
}

fn options(request: &SnippetRequest, code: &Code, rows: &mut Vec<String>) {
    if request.is("HEAD") && !request.has_body() {
        rows.push("nobody = TRUE".to_owned());
    } else if !request.is("GET") || request.has_body() {
        rows.push(format!("customrequest = {}", text(&request.method)));
    }
    let headers = headers(request);
    if !headers.is_empty() {
        rows.push(format!("httpheader = {}", code.list("c(", &headers, ")")));
    }
    if let Some(login) = &request.login {
        rows.push(format!("userpwd = {}", text(&login.pair())));
        rows.push(format!(
            "httpauth = AUTH_{}",
            login.kind.to_ascii_uppercase()
        ));
    }
    if request.follow_redirects {
        rows.push("followlocation = TRUE".to_owned());
    }
    if request.timeout_ms > 0 {
        rows.push(format!("timeout.ms = {}L", request.timeout_ms));
    }
    if !request.verify_tls {
        rows.push("ssl.verifypeer = FALSE".to_owned());
        rows.push("ssl.verifyhost = FALSE".to_owned());
    }
}

fn part(part: &SnippetPart) -> String {
    let value = match &part.content {
        PartContent::Text(value) => text(value),
        PartContent::File { path, .. } => {
            let kind = part.content_type.as_deref();
            let kind = kind.map_or(String::new(), |kind| {
                format!(", contentType = {}", text(kind))
            });
            format!("fileUpload(filename = {}{kind})", text(path))
        }
    };
    format!("{} = {value}", text(&part.name))
}

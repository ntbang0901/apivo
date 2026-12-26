use super::{super::*, headers, pair, read, text};
use crate::snippet::{
    form,
    option::{FOLLOW, INDENT_4, SPACES, TIMEOUT, TRIM},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "php-guzzle",
    language: "PHP",
    library: "Guzzle",
    highlight: "php",
    options: &[SPACES, INDENT_4, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic", "digest", "ntlm"],
    lacks: &[],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    code.lines(&[
        "<?php",
        "",
        "require 'vendor/autoload.php';",
        "",
        "$client = new \\GuzzleHttp\\Client();",
    ]);
    let rows = rows(request, code);
    let (method, url) = (text(&request.method), text(&request.url));
    code.block(
        format!("$response = $client->request({method}, {url}, ["),
        "]);",
        |code| {
            for row in rows {
                code.line(format!("{row},"));
            }
        },
    );
    code.line("echo $response->getBody();");
}

fn rows(request: &SnippetRequest, code: &mut Code) -> Vec<String> {
    let mut rows = vec![];
    code.nest(|code| {
        let headers = headers(request);
        if !headers.is_empty() {
            rows.push(format!("'headers' => {}", code.list("[", &headers, "]")));
        }
        match &request.body {
            SnippetBody::None => {}
            SnippetBody::Text(body) => rows.push(format!("'body' => {}", text(body))),
            SnippetBody::Form(fields) => {
                rows.push(format!("'body' => {}", text(&form::encoded(fields))));
            }
            SnippetBody::File(path) => rows.push(format!("'body' => {}", read(path))),
            SnippetBody::Multipart(parts) => {
                let parts: Vec<_> = parts.iter().map(part).collect();
                rows.push(format!("'multipart' => {}", code.list("[", &parts, "]")));
            }
        }
    });
    if let Some(login) = &request.login {
        let kind = if login.is("basic") {
            String::new()
        } else {
            format!(", {}", text(&login.kind))
        };
        let (user, password) = (text(&login.user()), text(login.password()));
        rows.push(format!("'auth' => [{user}, {password}{kind}]"));
    }
    if !request.follow_redirects {
        rows.push("'allow_redirects' => false".to_owned());
    }
    if request.timeout_ms > 0 {
        let seconds = f64::from(request.timeout_ms) / 1000.0;
        rows.push(format!("'timeout' => {seconds}"));
    }
    if !request.verify_tls {
        rows.push("'verify' => false".to_owned());
    }
    if request.http2 {
        rows.push("'version' => 2.0".to_owned());
    }
    // Không có dòng này thì response 4xx, 5xx làm chương trình dừng trước khi in được gì.
    rows.push("'http_errors' => false".to_owned());
    rows
}

fn part(part: &SnippetPart) -> String {
    let mut rows = vec![pair("name", &part.name)];
    match &part.content {
        PartContent::Text(value) => rows.push(pair("contents", value)),
        PartContent::File { path, name, .. } => {
            rows.push(format!("'contents' => fopen({}, 'r')", text(path)));
            rows.push(pair("filename", name));
        }
    }
    if let Some(kind) = &part.content_type {
        rows.push(format!("'headers' => [{}]", pair("Content-Type", kind)));
    }
    format!("[{}]", rows.join(", "))
}

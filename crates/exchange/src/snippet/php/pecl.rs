use super::{super::*, headers, joined, pair, text};
use crate::snippet::{
    form,
    option::{FOLLOW, INDENT_4, SPACES, TIMEOUT, TRIM},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "php-pecl-http",
    language: "PHP",
    library: "pecl_http",
    highlight: "php",
    options: &[SPACES, INDENT_4, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic", "digest", "ntlm"],
    lacks: &[Gap::Http2],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    code.line("<?php");
    code.blank();
    let mut headers = headers(request);
    let body = match &request.body {
        SnippetBody::None => None,
        SnippetBody::Text(body) => Some(text(body)),
        SnippetBody::Form(fields) => Some(text(&form::encoded(fields))),
        SnippetBody::File(path) => {
            code.line(format!(
                "$body = new http\\Message\\Body(fopen({}, 'r'));",
                text(path)
            ));
            None
        }
        SnippetBody::Multipart(parts) => {
            let form = form::multipart(parts);
            headers.push(pair("Content-Type", &form.content_type));
            Some(joined(&form, code))
        }
    };
    if let Some(body) = body {
        code.line("$body = new http\\Message\\Body();");
        code.line(format!("$body->append({body});"));
    }
    if request.has_body() {
        code.blank();
    }
    let (method, url) = (text(&request.method), text(&request.url));
    let headers = code.list("[", &headers, "]");
    code.line(format!(
        "$request = new http\\Client\\Request({method}, {url}, {headers});"
    ));
    if request.has_body() {
        code.line("$request->setBody($body);");
    }
    options(request, code);
    code.blank();
    code.lines(&[
        "$client = new http\\Client();",
        "$client->enqueue($request)->send();",
        "echo $client->getResponse()->getBody();",
    ]);
}

fn options(request: &SnippetRequest, code: &mut Code) {
    let mut rows = vec![];
    if request.follow_redirects {
        rows.push("'redirect' => 10".to_owned());
    }
    if request.timeout_ms > 0 {
        let seconds = f64::from(request.timeout_ms) / 1000.0;
        rows.push(format!("'timeout' => {seconds}"));
    }
    if !request.verify_tls {
        rows.push("'ssl' => ['verifypeer' => false, 'verifyhost' => false]".to_owned());
    }
    if let Some(login) = &request.login {
        rows.push(format!("'httpauth' => {}", text(&login.pair())));
        let kind = login.kind.to_ascii_uppercase();
        rows.push(format!("'httpauthtype' => http\\Client\\Curl\\AUTH_{kind}"));
    }
    if !rows.is_empty() {
        code.line(format!(
            "$request->setOptions({});",
            code.list("[", &rows, "]")
        ));
    }
}

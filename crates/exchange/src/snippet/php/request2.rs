use super::{super::*, joined, text};
use crate::snippet::{
    form,
    option::{FOLLOW, INDENT_4, SPACES, TIMEOUT, TRIM},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "php-http-request2",
    language: "PHP",
    library: "HTTP_Request2",
    highlight: "php",
    options: &[SPACES, INDENT_4, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic", "digest"],
    lacks: &[Gap::Http2],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    code.lines(&["<?php", "", "require 'vendor/autoload.php';", ""]);
    let (method, url) = (text(&request.method), text(&request.url));
    code.line(format!("$request = new HTTP_Request2({url}, {method});"));
    config(request, code);
    for (name, value) in &request.headers {
        let (name, value) = (text(name), text(value));
        code.line(format!("$request->setHeader({name}, {value});"));
    }
    if let Some(login) = &request.login {
        let kind = if login.is("digest") {
            "DIGEST"
        } else {
            "BASIC"
        };
        let (user, password) = (text(&login.user()), text(login.password()));
        code.line(format!(
            "$request->setAuth({user}, {password}, HTTP_Request2::AUTH_{kind});"
        ));
    }
    match &request.body {
        SnippetBody::None => {}
        SnippetBody::Text(body) => code.line(format!("$request->setBody({});", text(body))),
        SnippetBody::Form(fields) => {
            code.line(format!(
                "$request->setBody({});",
                text(&form::encoded(fields))
            ));
        }
        SnippetBody::File(path) => {
            code.line(format!("$request->setBody({}, true);", text(path)));
        }
        SnippetBody::Multipart(parts) => {
            let form = form::multipart(parts);
            code.line(format!(
                "$request->setHeader('Content-Type', {});",
                text(&form.content_type)
            ));
            let body = joined(&form, code);
            code.line(format!("$request->setBody({body});"));
        }
    }
    code.blank();
    code.line("$response = $request->send();");
    code.line("echo $response->getBody();");
}

fn config(request: &SnippetRequest, code: &mut Code) {
    let follow = request.follow_redirects;
    let mut rows = vec![format!("'follow_redirects' => {follow}")];
    if request.timeout_ms > 0 {
        // The library only takes whole seconds.
        rows.push(format!(
            "'timeout' => {}",
            request.timeout_ms.div_ceil(1000)
        ));
    }
    if !request.verify_tls {
        rows.push("'ssl_verify_peer' => false".to_owned());
        rows.push("'ssl_verify_host' => false".to_owned());
    }
    code.line(format!(
        "$request->setConfig({});",
        code.list("[", &rows, "]")
    ));
}

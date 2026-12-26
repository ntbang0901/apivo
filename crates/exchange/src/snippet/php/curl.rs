use super::{super::*, joined, read, text};
use crate::snippet::{
    form,
    option::{FOLLOW, INDENT_4, SPACES, TIMEOUT, TRIM},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "php-curl",
    language: "PHP",
    library: "cURL",
    highlight: "php",
    options: &[SPACES, INDENT_4, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic", "digest", "ntlm", "awsv4"],
    lacks: &[],
    types_forms: true,
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    code.line("<?php");
    code.blank();
    code.line("$curl = curl_init();");
    code.blank();
    code.block("curl_setopt_array($curl, [", "]);", |code| {
        let mut rows = vec![
            format!("CURLOPT_URL => {}", text(&request.url)),
            "CURLOPT_RETURNTRANSFER => true".to_owned(),
        ];
        method(request, &mut rows);
        login(request, &mut rows);
        body(request, code, &mut rows);
        limits(request, &mut rows);
        for row in rows {
            code.line(format!("{row},"));
        }
    });
    code.blank();
    code.line("$response = curl_exec($curl);");
    code.block("if ($response === false) {", "}", |code| {
        code.line("throw new RuntimeException(curl_error($curl));");
    });
    code.line("curl_close($curl);");
    code.line("echo $response;");
}

fn method(request: &SnippetRequest, rows: &mut Vec<String>) {
    let implied = if request.has_body() { "POST" } else { "GET" };
    if request.is("HEAD") && !request.has_body() {
        rows.push("CURLOPT_NOBODY => true".to_owned());
    } else if !request.is(implied) {
        rows.push(format!(
            "CURLOPT_CUSTOMREQUEST => {}",
            text(&request.method)
        ));
    }
}

fn login(request: &SnippetRequest, rows: &mut Vec<String>) {
    let Some(login) = &request.login else {
        return;
    };
    match login.kind.as_str() {
        "digest" => rows.push("CURLOPT_HTTPAUTH => CURLAUTH_DIGEST".to_owned()),
        "ntlm" => rows.push("CURLOPT_HTTPAUTH => CURLAUTH_NTLM".to_owned()),
        "awsv4" => rows.push(format!("CURLOPT_AWS_SIGV4 => {}", text(&login.aws_scope()))),
        _ => {}
    }
    rows.push(format!("CURLOPT_USERPWD => {}", text(&login.pair())));
}

fn body(request: &SnippetRequest, code: &Code, rows: &mut Vec<String>) {
    let mut headers: Vec<_> = request
        .headers
        .iter()
        .map(|(name, value)| match value.as_str() {
            // Dấu chấm phẩy là cách curl gửi một header trống.
            "" => format!("{name};"),
            value => format!("{name}: {value}"),
        })
        .collect();
    let mut fields = None;
    match &request.body {
        SnippetBody::None => {}
        SnippetBody::Text(body) => fields = Some(text(body)),
        SnippetBody::Form(form) => fields = Some(text(&form::encoded(form))),
        SnippetBody::File(path) => fields = Some(read(path)),
        SnippetBody::Multipart(parts) if is_simple(parts) => {
            let parts: Vec<_> = parts.iter().map(part).collect();
            fields = Some(code.list("[", &parts, "]"));
        }
        SnippetBody::Multipart(parts) => {
            let form = form::multipart(parts);
            headers.push(format!("Content-Type: {}", form.content_type));
            fields = Some(joined(&form, code));
        }
    }
    let is_plain = matches!(request.body, SnippetBody::Text(_) | SnippetBody::File(_));
    if is_plain && request.header("content-type").is_none() {
        // curl tự đặt kiểu form cho mọi body nếu không bảo nó bỏ đi.
        headers.push("Content-Type:".to_owned());
    }
    if !headers.is_empty() {
        let headers: Vec<_> = headers.iter().map(|line| text(line)).collect();
        rows.push(format!(
            "CURLOPT_HTTPHEADER => {}",
            code.list("[", &headers, "]")
        ));
    }
    rows.extend(fields.map(|fields| format!("CURLOPT_POSTFIELDS => {fields}")));
}

/// Mảng của PHP chỉ giữ được một giá trị cho mỗi tên, và không đặt được kiểu cho phần chữ.
fn is_simple(parts: &[SnippetPart]) -> bool {
    parts.iter().enumerate().all(|(index, part)| {
        let is_new = parts[..index].iter().all(|before| before.name != part.name);
        is_new && (part.is_file() || part.content_type.is_none())
    })
}

fn part(part: &SnippetPart) -> String {
    let name = text(&part.name);
    match &part.content {
        PartContent::Text(value) => format!("{name} => {}", text(value)),
        PartContent::File {
            path, name: file, ..
        } => format!(
            "{name} => new CURLFile({}, {}, {})",
            text(path),
            text(part.content_type.as_deref().unwrap_or_default()),
            text(file)
        ),
    }
}

fn limits(request: &SnippetRequest, rows: &mut Vec<String>) {
    if request.follow_redirects {
        rows.push("CURLOPT_FOLLOWLOCATION => true".to_owned());
    }
    if request.timeout_ms > 0 {
        rows.push(format!("CURLOPT_TIMEOUT_MS => {}", request.timeout_ms));
    }
    if !request.verify_tls {
        rows.push("CURLOPT_SSL_VERIFYPEER => false".to_owned());
        rows.push("CURLOPT_SSL_VERIFYHOST => 0".to_owned());
    }
    if request.http2 {
        rows.push("CURLOPT_HTTP_VERSION => CURL_HTTP_VERSION_2TLS".to_owned());
    }
}

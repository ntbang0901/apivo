use super::{
    form,
    option::{FOLLOW, FRAME, INDENT_2, SPACES, TIMEOUT, TRIM},
    quote::{by_line, c as text},
    *,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "c-libcurl",
    language: "C",
    library: "libcurl",
    highlight: "c",
    options: &[FRAME, SPACES, INDENT_2, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic", "digest", "ntlm", "awsv4"],
    lacks: &[],
    types_forms: true,
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    let framed = chosen.toggle("frame");
    if framed {
        code.line("#include <stdio.h>");
        code.line("#include <curl/curl.h>");
        code.blank();
    }
    code.framed(framed, "int main(void) {", "}", |code| {
        code.line("CURL *curl = curl_easy_init();");
        method(request, code);
        set(code, "URL", text(&request.url));
        login(request, code);
        let has_headers = headers(request, code);
        body(request, code);
        limits(request, code);
        code.blank();
        code.line("CURLcode result = curl_easy_perform(curl);");
        code.block("if (result != CURLE_OK) {", "}", |code| {
            code.line("fprintf(stderr, \"%s\\n\", curl_easy_strerror(result));");
        });
        code.blank();
        if has_headers {
            code.line("curl_slist_free_all(headers);");
        }
        if !request.parts().is_empty() {
            code.line("curl_mime_free(form);");
        }
        if matches!(request.body, SnippetBody::File(_)) {
            code.line("fclose(file);");
        }
        code.line("curl_easy_cleanup(curl);");
        if framed {
            code.line("return (int)result;");
        }
    });
}

fn set(code: &mut Code, option: &str, value: impl std::fmt::Display) {
    code.line(format!(
        "curl_easy_setopt(curl, CURLOPT_{option}, {value});"
    ));
}

fn method(request: &SnippetRequest, code: &mut Code) {
    // Body làm curl tự dùng POST. Ghi CUSTOMREQUEST thì nó giữ nguyên method cả khi bị chuyển hướng.
    let implied = if request.has_body() { "POST" } else { "GET" };
    if request.is("HEAD") && !request.has_body() {
        set(code, "NOBODY", "1L");
    } else if !request.is(implied) {
        set(code, "CUSTOMREQUEST", text(&request.method));
    }
}

fn login(request: &SnippetRequest, code: &mut Code) {
    let Some(login) = &request.login else {
        return;
    };
    match login.kind.as_str() {
        "digest" => set(code, "HTTPAUTH", "CURLAUTH_DIGEST"),
        "ntlm" => set(code, "HTTPAUTH", "CURLAUTH_NTLM"),
        "awsv4" => set(code, "AWS_SIGV4", text(&login.aws_scope())),
        _ => {}
    }
    set(code, "USERPWD", text(&login.pair()));
}

fn headers(request: &SnippetRequest, code: &mut Code) -> bool {
    let mut lines: Vec<_> = request
        .headers
        .iter()
        .map(|(name, value)| match value.as_str() {
            // Dấu chấm phẩy là cách curl gửi một header trống.
            "" => format!("{name};"),
            value => format!("{name}: {value}"),
        })
        .collect();
    let is_plain = matches!(request.body, SnippetBody::Text(_) | SnippetBody::File(_));
    if is_plain && request.header("content-type").is_none() {
        // curl tự đặt kiểu form cho mọi body nếu không bảo nó bỏ đi.
        lines.push("Content-Type:".to_owned());
    }
    if lines.is_empty() {
        return false;
    }
    code.blank();
    code.line("struct curl_slist *headers = NULL;");
    for line in lines {
        code.line(format!(
            "headers = curl_slist_append(headers, {});",
            text(&line)
        ));
    }
    set(code, "HTTPHEADER", "headers");
    true
}

fn body(request: &SnippetRequest, code: &mut Code) {
    if !request.has_body() {
        return;
    }
    code.blank();
    match &request.body {
        SnippetBody::None => {}
        SnippetBody::Text(body) => {
            let body = code.hang(&by_line(body, text), "");
            set(code, "POSTFIELDS", body);
        }
        SnippetBody::Form(fields) => set(code, "POSTFIELDS", text(&form::encoded(fields))),
        SnippetBody::File(path) => {
            code.line(format!("FILE *file = fopen({}, \"rb\");", text(path)));
            code.lines(&[
                "fseek(file, 0, SEEK_END);",
                "curl_off_t size = ftell(file);",
                "rewind(file);",
            ]);
            set(code, "POST", "1L");
            set(code, "READDATA", "file");
            set(code, "POSTFIELDSIZE_LARGE", "size");
        }
        SnippetBody::Multipart(parts) => {
            code.line("curl_mime *form = curl_mime_init(curl);");
            code.line("curl_mimepart *part;");
            for one in parts {
                part(one, code);
            }
            set(code, "MIMEPOST", "form");
        }
    }
}

fn part(part: &SnippetPart, code: &mut Code) {
    code.line("part = curl_mime_addpart(form);");
    code.line(format!("curl_mime_name(part, {});", text(&part.name)));
    match &part.content {
        PartContent::Text(value) => {
            let value = code.hang(&by_line(value, text), "");
            code.line(format!(
                "curl_mime_data(part, {value}, CURL_ZERO_TERMINATED);"
            ));
        }
        PartContent::File { path, name, .. } => {
            code.line(format!("curl_mime_filedata(part, {});", text(path)));
            if name != request::file_name(path) {
                code.line(format!("curl_mime_filename(part, {});", text(name)));
            }
        }
    }
    if let Some(kind) = &part.content_type {
        code.line(format!("curl_mime_type(part, {});", text(kind)));
    }
}

fn limits(request: &SnippetRequest, code: &mut Code) {
    if request.follow_redirects {
        set(code, "FOLLOWLOCATION", "1L");
    }
    if request.timeout_ms > 0 {
        set(code, "TIMEOUT_MS", format!("{}L", request.timeout_ms));
    }
    if !request.verify_tls {
        set(code, "SSL_VERIFYPEER", "0L");
        set(code, "SSL_VERIFYHOST", "0L");
    }
    if request.http2 {
        set(code, "HTTP_VERSION", "CURL_HTTP_VERSION_2TLS");
    }
}

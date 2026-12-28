use super::{
    form::quoted,
    option::{FOLLOW, FRAME, INDENT_4, SPACES, TIMEOUT, TRIM},
    quote::{by_line, kotlin as text},
    *,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "kotlin-okhttp",
    language: "Kotlin",
    library: "OkHttp",
    highlight: "kotlin",
    options: &[FRAME, SPACES, INDENT_4, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::HeaderLetters, Gap::Insecure, Gap::BodyOfGet],
    types_forms: true,
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    let framed = chosen.toggle("frame");
    let mut program = code.child();
    program.framed(framed, "fun main() {", "}", |code| {
        client(request, code);
        code.blank();
        let body = body(request, code);
        build(request, &body, code);
        code.blank();
        code.block(
            "client.newCall(request).execute().use { response ->",
            "}",
            |code| code.line("println(response.body?.string())"),
        );
    });
    if framed {
        imports(&program, code);
    }
    code.append(program);
}

fn imports(program: &Code, code: &mut Code) {
    for (used, name) in [
        ("File(", "java.io.File"),
        ("TimeUnit.", "java.util.concurrent.TimeUnit"),
        ("", "okhttp3.*"),
        (".toMediaType()", "okhttp3.MediaType.Companion.toMediaType"),
        (
            ".asRequestBody(",
            "okhttp3.RequestBody.Companion.asRequestBody",
        ),
        (
            ".toRequestBody(",
            "okhttp3.RequestBody.Companion.toRequestBody",
        ),
    ] {
        if program.mentions(used) {
            code.line(format!("import {name}"));
        }
    }
    code.blank();
}

fn client(request: &SnippetRequest, code: &mut Code) {
    let mut steps = vec![];
    if !request.follow_redirects {
        steps.push(".followRedirects(false)".to_owned());
    }
    if request.timeout_ms > 0 {
        let millis = request.timeout_ms;
        steps.push(format!(".callTimeout({millis}, TimeUnit.MILLISECONDS)"));
    }
    if steps.is_empty() {
        code.line("val client = OkHttpClient()");
        return;
    }
    code.line("val client = OkHttpClient.Builder()");
    code.nest(|code| {
        for step in steps {
            code.line(step);
        }
        code.line(".build()");
    });
}

/// OkHttp does not let these methods go without a body.
fn needs_empty_body(request: &SnippetRequest) -> bool {
    let wants = ["POST", "PUT", "PATCH", "PROPPATCH", "REPORT"];
    !request.has_body() && wants.contains(&request.method.as_str())
}

fn media(kind: Option<&str>) -> String {
    kind.map_or(String::new(), |kind| {
        format!("{}.toMediaType()", text(kind))
    })
}

/// Convert the text to bytes first, since OkHttp adds a charset to Content-Type when given a string.
fn bytes(value: &str, kind: Option<&str>, code: &Code) -> String {
    let lines = by_line(value, text);
    let value = if lines.len() > 1 {
        format!("({})", code.hang(&lines, " +"))
    } else {
        lines.concat()
    };
    format!("{value}.toByteArray().toRequestBody({})", media(kind))
}

fn body(request: &SnippetRequest, code: &mut Code) -> String {
    let kind = request.header("content-type");
    let value = match &request.body {
        SnippetBody::None if needs_empty_body(request) => {
            return "ByteArray(0).toRequestBody()".to_owned();
        }
        SnippetBody::None => return "null".to_owned(),
        SnippetBody::Text(value) => bytes(value, kind, code),
        SnippetBody::File(path) => {
            format!("File({}).asRequestBody({})", text(path), media(kind))
        }
        SnippetBody::Form(fields) => {
            code.line("val body = FormBody.Builder()");
            code.nest(|code| {
                for (name, value) in fields {
                    code.line(format!(".add({}, {})", text(name), text(value)));
                }
                code.line(".build()");
            });
            return "body".to_owned();
        }
        SnippetBody::Multipart(parts) => {
            code.line("val body = MultipartBody.Builder()");
            code.nest(|code| {
                code.line(".setType(MultipartBody.FORM)");
                for part in parts {
                    let part = multipart(part, code);
                    code.line(part);
                }
                code.line(".build()");
            });
            return "body".to_owned();
        }
    };
    code.line(format!("val body = {value}"));
    "body".to_owned()
}

fn multipart(part: &SnippetPart, code: &Code) -> String {
    let kind = part.content_type.as_deref();
    let name = text(&part.name);
    match &part.content {
        PartContent::Text(value) if kind.is_none() => {
            format!(".addFormDataPart({name}, {})", text(value))
        }
        PartContent::Text(value) => {
            let disposition = text(&format!("form-data; name=\"{}\"", quoted(&part.name)));
            let body = bytes(value, kind, code);
            format!(".addPart(Headers.headersOf(\"Content-Disposition\", {disposition}), {body})")
        }
        PartContent::File {
            path, name: file, ..
        } => format!(
            ".addFormDataPart({name}, {}, File({}).asRequestBody({}))",
            text(file),
            text(path),
            media(kind)
        ),
    }
}

fn build(request: &SnippetRequest, body: &str, code: &mut Code) {
    let is_plain = matches!(request.body, SnippetBody::Text(_) | SnippetBody::File(_));
    code.line("val request = Request.Builder()");
    code.nest(|code| {
        code.line(format!(".url({})", text(&request.url)));
        code.line(format!(".method({}, {body})", text(&request.method)));
        for (name, value) in &request.headers {
            // The body already carries its content type.
            if is_plain && name.eq_ignore_ascii_case("content-type") {
                continue;
            }
            code.line(format!(".addHeader({}, {})", text(name), text(value)));
        }
        if let Some(login) = &request.login {
            let (user, password) = (text(&login.user()), text(login.password()));
            code.line(format!(
                ".addHeader(\"Authorization\", Credentials.basic({user}, {password}, Charsets.UTF_8))"
            ));
        }
        code.line(".build()");
    });
}

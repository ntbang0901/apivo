use super::{super::*, long_text, program, text};
use crate::snippet::{
    form::quoted,
    option::{FOLLOW, FRAME, INDENT_4, SPACES, TIMEOUT, TRIM},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "java-okhttp",
    language: "Java",
    library: "OkHttp",
    highlight: "java",
    options: &[FRAME, SPACES, INDENT_4, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::HeaderLetters, Gap::Insecure, Gap::BodyOfGet],
    types_forms: true,
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    let mut imports = vec!["okhttp3.*"];
    let has_text = request.login.is_some()
        || matches!(request.body, SnippetBody::Text(_))
        || request.needs(Gap::TextPartType);
    if has_text {
        imports.push("java.nio.charset.StandardCharsets");
    }
    if request.has_files() {
        imports.push("java.io.File");
    }
    if request.timeout_ms > 0 {
        imports.push("java.util.concurrent.TimeUnit");
    }
    program(code, chosen.toggle("frame"), &imports, |code| {
        client(request, code);
        let body = body(request, code);
        build(request, body, code);
        code.block(
            "try (Response response = client.newCall(request).execute()) {",
            "}",
            |code| code.line("System.out.println(response.body().string());"),
        );
    });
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
        code.line("OkHttpClient client = new OkHttpClient();");
        return;
    }
    code.line("OkHttpClient client = new OkHttpClient.Builder()");
    code.nest(|code| {
        for step in steps {
            code.line(step);
        }
        code.line(".build();");
    });
}

/// Convert the text to bytes first, since OkHttp adds a charset to Content-Type when given a string.
fn bytes(value: &str, kind: Option<&str>, code: &Code) -> String {
    let lines = long_text(value, code);
    let value = if lines.contains(" +\n") {
        format!("({lines})")
    } else {
        lines
    };
    format!(
        "RequestBody.create({value}.getBytes(StandardCharsets.UTF_8), {})",
        media(kind)
    )
}

fn media(kind: Option<&str>) -> String {
    match kind {
        Some(kind) => format!("MediaType.parse({})", text(kind)),
        None => "null".to_owned(),
    }
}

/// Return the body expression.
fn body(request: &SnippetRequest, code: &mut Code) -> &'static str {
    let kind = request.header("content-type");
    let value = match &request.body {
        SnippetBody::None => {
            // OkHttp does not let these methods go without a body.
            let wants = ["POST", "PUT", "PATCH", "PROPPATCH", "REPORT"];
            return if wants.contains(&request.method.as_str()) {
                "RequestBody.create(new byte[0], null)"
            } else {
                "null"
            };
        }
        SnippetBody::Text(value) => bytes(value, kind, code),
        SnippetBody::File(path) => {
            format!(
                "RequestBody.create(new File({}), {})",
                text(path),
                media(kind)
            )
        }
        SnippetBody::Form(fields) => {
            code.line("RequestBody body = new FormBody.Builder()");
            code.nest(|code| {
                for (name, value) in fields {
                    code.line(format!(".add({}, {})", text(name), text(value)));
                }
                code.line(".build();");
            });
            return "body";
        }
        SnippetBody::Multipart(parts) => {
            code.line("RequestBody body = new MultipartBody.Builder()");
            code.nest(|code| {
                code.line(".setType(MultipartBody.FORM)");
                for part in parts {
                    let part = multipart(part, code);
                    code.line(part);
                }
                code.line(".build();");
            });
            return "body";
        }
    };
    code.line(format!("RequestBody body = {value};"));
    "body"
}

fn multipart(part: &SnippetPart, code: &Code) -> String {
    let kind = part.content_type.as_deref();
    match (&part.content, kind) {
        (PartContent::Text(value), None) => {
            format!(".addFormDataPart({}, {})", text(&part.name), text(value))
        }
        (PartContent::Text(value), kind) => {
            let disposition = format!("form-data; name=\"{}\"", quoted(&part.name));
            format!(
                ".addPart(Headers.of(\"Content-Disposition\", {}), {})",
                text(&disposition),
                bytes(value, kind, code)
            )
        }
        (PartContent::File { path, name, .. }, kind) => format!(
            ".addFormDataPart({}, {}, RequestBody.create(new File({}), {}))",
            text(&part.name),
            text(name),
            text(path),
            media(kind)
        ),
    }
}

fn build(request: &SnippetRequest, body: &str, code: &mut Code) {
    let is_plain = matches!(request.body, SnippetBody::Text(_) | SnippetBody::File(_));
    code.line("Request request = new Request.Builder()");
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
                ".addHeader(\"Authorization\", Credentials.basic({user}, {password}, StandardCharsets.UTF_8))"
            ));
        }
        code.line(".build();");
    });
    code.blank();
}

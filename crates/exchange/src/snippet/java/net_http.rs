use super::{super::*, long_text, program, text};
use crate::snippet::{
    form::{self, Segment, strict_url},
    option::{FOLLOW, FRAME, INDENT_4, SPACES, TIMEOUT, TRIM},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "java-net-http",
    language: "Java",
    library: "java.net.http",
    highlight: "java",
    options: &[FRAME, SPACES, INDENT_4, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::HeaderLetters, Gap::Insecure],
    types_forms: false,
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    let mut imports = vec![
        "java.net.URI",
        "java.net.http.HttpClient",
        "java.net.http.HttpRequest",
        "java.net.http.HttpResponse",
    ];
    if request.login.is_some() {
        imports.extend(["java.nio.charset.StandardCharsets", "java.util.Base64"]);
    }
    if request.timeout_ms > 0 {
        imports.push("java.time.Duration");
    }
    if request.has_files() {
        imports.push("java.nio.file.Path");
    }
    program(code, chosen.toggle("frame"), &imports, |code| {
        if request.header("host").is_some() {
            // Java forbids setting Host without this line.
            code.line("System.setProperty(\"jdk.httpclient.allowRestrictedHeaders\", \"host\");");
        }
        client(request, code);
        build(request, code);
        code.line("HttpResponse<String> response = client.send(request, HttpResponse.BodyHandlers.ofString());");
        code.line("System.out.println(response.body());");
    });
}

fn client(request: &SnippetRequest, code: &mut Code) {
    let version = if request.http2 { "HTTP_2" } else { "HTTP_1_1" };
    let redirect = if request.follow_redirects {
        "NORMAL"
    } else {
        "NEVER"
    };
    code.line("HttpClient client = HttpClient.newBuilder()");
    code.nest(|code| {
        code.line(format!(".version(HttpClient.Version.{version})"));
        code.line(format!(".followRedirects(HttpClient.Redirect.{redirect})"));
        code.line(".build();");
    });
}

fn build(request: &SnippetRequest, code: &mut Code) {
    let publisher = |code: &Code, value: &str| {
        let value = long_text(value, code);
        format!("HttpRequest.BodyPublishers.ofString({value})")
    };
    let file = |path: &str| format!("HttpRequest.BodyPublishers.ofFile(Path.of({}))", text(path));
    let mut form_type = None;
    let body = match &request.body {
        SnippetBody::None => "HttpRequest.BodyPublishers.noBody()".to_owned(),
        SnippetBody::Text(body) => code.nested(|code| publisher(code, body)),
        SnippetBody::Form(fields) => publisher(code, &form::encoded(fields)),
        SnippetBody::File(path) => file(path),
        SnippetBody::Multipart(parts) => {
            let form = form::multipart(parts);
            form_type = Some(form.content_type);
            code.line("HttpRequest.BodyPublisher body = HttpRequest.BodyPublishers.concat(");
            code.nest(|code| {
                let last = form.segments.len() - 1;
                for (index, segment) in form.segments.iter().enumerate() {
                    let segment = match segment {
                        Segment::Text(text) => publisher(code, text),
                        Segment::File(path) => file(path),
                    };
                    code.line(format!("{segment}{}", if index < last { "," } else { "" }));
                }
            });
            code.line(");");
            "body".to_owned()
        }
    };
    code.line("HttpRequest request = HttpRequest.newBuilder()");
    code.nest(|code| {
        code.line(format!(".uri(URI.create({}))", text(&strict_url(&request.url))));
        for (name, value) in &request.headers {
            code.line(format!(".header({}, {})", text(name), text(value)));
        }
        if let Some(kind) = form_type {
            code.line(format!(".header(\"Content-Type\", {})", text(&kind)));
        }
        if let Some(login) = &request.login {
            let pair = text(&login.pair());
            code.line(format!(
                ".header(\"Authorization\", \"Basic \" + Base64.getEncoder().encodeToString({pair}.getBytes(StandardCharsets.UTF_8)))"
            ));
        }
        if request.timeout_ms > 0 {
            code.line(format!(
                ".timeout(Duration.ofMillis({}))",
                request.timeout_ms
            ));
        }
        code.line(format!(".method({}, {body})", text(&request.method)));
        code.line(".build();");
    });
    code.blank();
}

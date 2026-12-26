use super::{super::*, long_text, program, text};
use crate::snippet::option::{FOLLOW, FRAME, INDENT_4, SPACES, TIMEOUT, TRIM};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "java-unirest",
    language: "Java",
    library: "Unirest",
    highlight: "java",
    options: &[FRAME, SPACES, INDENT_4, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::HeaderLetters],
    types_forms: true,
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    let mut imports = vec!["kong.unirest.core.*"];
    if matches!(request.body, SnippetBody::File(_)) {
        imports.extend(["java.nio.file.Files", "java.nio.file.Path"]);
    }
    if request.parts().iter().any(SnippetPart::is_file) {
        imports.push("java.io.FileInputStream");
    }
    program(code, chosen.toggle("frame"), &imports, |code| {
        config(request, code);
        code.line(format!(
            "HttpResponse<String> response = Unirest.request({}, {})",
            text(&request.method),
            text(&request.url)
        ));
        code.nest(|code| {
            for (name, value) in &request.headers {
                code.line(format!(".header({}, {})", text(name), text(value)));
            }
            if let Some(login) = &request.login {
                let (user, password) = (text(&login.user()), text(login.password()));
                code.line(format!(".basicAuth({user}, {password})"));
            }
            body(request, code);
            code.line(".asString();");
        });
        code.line("System.out.println(response.getBody());");
    });
}

fn config(request: &SnippetRequest, code: &mut Code) {
    if request.timeout_ms > 0 {
        let millis = request.timeout_ms;
        code.line(format!("Unirest.config().requestTimeout({millis});"));
    }
    if !request.follow_redirects {
        code.line("Unirest.config().followRedirects(false);");
    }
    if !request.verify_tls {
        code.line("Unirest.config().verifySsl(false);");
    }
}

fn body(request: &SnippetRequest, code: &mut Code) {
    match &request.body {
        SnippetBody::None => {}
        SnippetBody::Text(body) => {
            let body = long_text(body, code);
            code.line(format!(".body({body})"));
        }
        SnippetBody::File(path) => {
            code.line(format!(
                ".body(Files.readAllBytes(Path.of({})))",
                text(path)
            ));
        }
        SnippetBody::Form(fields) => {
            for (name, value) in fields {
                code.line(format!(".field({}, {})", text(name), text(value)));
            }
        }
        SnippetBody::Multipart(parts) => {
            code.line(".multiPartContent()");
            for part in parts {
                let name = text(&part.name);
                let kind = part.content_type.as_deref().map(text);
                code.line(match (&part.content, kind) {
                    (PartContent::Text(value), None) => format!(".field({name}, {})", text(value)),
                    (PartContent::Text(value), Some(kind)) => {
                        format!(".field({name}, {}, {kind})", text(value))
                    }
                    (
                        PartContent::File {
                            path, name: file, ..
                        },
                        kind,
                    ) => format!(
                        ".field({name}, new FileInputStream({}), ContentType.create({}), {})",
                        text(path),
                        kind.unwrap_or_else(|| text("application/octet-stream")),
                        text(file)
                    ),
                });
            }
        }
    }
}

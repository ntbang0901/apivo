use super::{
    form::{self, Segment, strict_url},
    option::{TIMEOUT, TRIM},
    quote::{by_line, swift as text, swift_text},
    *,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "swift-urlsession",
    language: "Swift",
    library: "URLSession",
    highlight: "swift",
    options: &[TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::HeaderLetters, Gap::AlwaysRedirects, Gap::Insecure],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    code.line("import Foundation");
    code.blank();
    code.line(format!(
        "var request = URLRequest(url: URL(string: {})!)",
        text(&strict_url(&request.url))
    ));
    code.line(format!("request.httpMethod = {}", text(&request.method)));
    for (name, value) in &request.headers {
        header(name, &text(value), code);
    }
    if let Some(login) = &request.login {
        let pair = text(&login.pair());
        let value = format!("\"Basic \" + Data({pair}.utf8).base64EncodedString()");
        header("Authorization", &value, code);
    }
    if request.timeout_ms > 0 {
        let seconds = request.timeout_seconds();
        code.line(format!("request.timeoutInterval = {seconds}"));
    }
    body(request, code);
    code.blank();
    code.line("let (data, _) = try await URLSession.shared.data(for: request)");
    code.line("print(String(decoding: data, as: UTF8.self))");
}

fn header(name: &str, value: &str, code: &mut Code) {
    let name = text(name);
    code.line(format!(
        "request.setValue({value}, forHTTPHeaderField: {name})"
    ));
}

fn body(request: &SnippetRequest, code: &mut Code) {
    let file = |path: &str| format!("try Data(contentsOf: URL(fileURLWithPath: {}))", text(path));
    match &request.body {
        SnippetBody::None => {}
        SnippetBody::Text(body) => {
            code.line(format!(
                "request.httpBody = Data({}.utf8)",
                swift_text(body)
            ));
        }
        SnippetBody::Form(fields) => {
            let body = text(&form::encoded(fields));
            code.line(format!("request.httpBody = Data({body}.utf8)"));
        }
        SnippetBody::File(path) => code.line(format!("request.httpBody = {}", file(path))),
        SnippetBody::Multipart(parts) => {
            let form = form::multipart(parts);
            header("Content-Type", &text(&form.content_type), code);
            code.blank();
            code.line("var body = Data()");
            for segment in &form.segments {
                match segment {
                    Segment::File(path) => code.line(format!("body.append({})", file(path))),
                    // One statement per line, because one expression joining many strings makes the compiler very slow.
                    Segment::Text(value) => {
                        for line in by_line(value, text) {
                            code.line(format!("body.append(Data({line}.utf8))"));
                        }
                    }
                }
            }
            code.line("request.httpBody = body");
        }
    }
}

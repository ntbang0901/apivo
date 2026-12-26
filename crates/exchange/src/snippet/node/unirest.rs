use super::{super::*, auth, require};
use crate::snippet::{
    form,
    javascript::{Place, headers},
    option::{FOLLOW, INDENT_2, SPACES, TIMEOUT, TRIM},
    quote::{js, js_text},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "node-unirest",
    language: "Node.js",
    library: "Unirest",
    highlight: "javascript",
    options: &[SPACES, INDENT_2, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic", "digest"],
    lacks: &[Gap::HeaderLetters, Gap::Http2],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    require("unirest", code);
    if matches!(request.body, SnippetBody::File(_)) {
        require("fs", code);
    }
    code.blank();
    let (method, url) = (js(&request.method), js(&request.url));
    code.line(format!("unirest({method}, {url})"));
    code.nest(|code| {
        steps(request, code);
        code.block(".end((response) => {", "});", |code| {
            code.line("if (response.error) throw response.error;");
            code.line("console.log(response.raw_body);");
        });
    });
}

fn steps(request: &SnippetRequest, code: &mut Code) {
    let mut plain = request.clone();
    if let Some(login) = plain.login.take() {
        code.line(format!(".auth({})", auth(&login)));
    }
    let headers = headers(&plain, Place::Node);
    if !headers.is_empty() {
        code.line(format!(".headers({})", code.list("{", &headers, "}")));
    }
    if !request.follow_redirects {
        code.line(".followRedirect(false)");
    }
    if request.timeout_ms > 0 {
        code.line(format!(".timeout({})", request.timeout_ms));
    }
    if !request.verify_tls {
        code.line(".strictSSL(false)");
    }
    match &request.body {
        SnippetBody::None => {}
        SnippetBody::Text(text) => code.line(format!(".send({})", js_text(text))),
        SnippetBody::Form(fields) => code.line(format!(".send({})", js(&form::encoded(fields)))),
        SnippetBody::File(path) => code.line(format!(".send(fs.readFileSync({}))", js(path))),
        SnippetBody::Multipart(parts) => parts.iter().for_each(|one| part(one, code)),
    }
}

fn part(part: &SnippetPart, code: &mut Code) {
    let name = js(&part.name);
    let kind = part.content_type.as_deref();
    let kind = kind.map(|kind| format!("contentType: {}", js(kind)));
    code.line(match &part.content {
        PartContent::Text(value) => {
            let options = kind.map_or(String::new(), |kind| format!(", {{ {kind} }}"));
            format!(".field({name}, {}{options})", js(value))
        }
        PartContent::File {
            path, name: file, ..
        } => {
            let mut options = vec![format!("filename: {}", js(file))];
            options.extend(kind);
            let options = options.join(", ");
            format!(".attach({name}, {}, {{ {options} }})", js(path))
        }
    });
}

use super::{super::*, Place, form_data, headers, pick_files};
use crate::snippet::{
    option::{INDENT_2, SPACES, TIMEOUT, TRIM},
    quote::{js, js_text},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "js-jquery",
    language: "JavaScript",
    library: "jQuery",
    highlight: "javascript",
    options: &[SPACES, INDENT_2, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[
        Gap::HeaderLetters,
        Gap::AlwaysRedirects,
        Gap::PickFile,
        Gap::Insecure,
        Gap::BrowserHeader,
        Gap::BodyOfGet,
        Gap::PartDetails,
    ],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    match &request.body {
        SnippetBody::Multipart(parts) => form_data(parts, Place::Browser, code),
        SnippetBody::File(_) => pick_files(code),
        _ => {}
    }
    if request.has_files() || !request.parts().is_empty() {
        code.blank();
    }
    let rows = rows(request, code);
    code.line(format!("$.ajax({})", code.list("{", &rows, "}")));
    code.nest(|code| {
        code.line(".done((text) => console.log(text))");
        code.line(".fail((request, status, error) => console.error(status, error));");
    });
}

fn rows(request: &SnippetRequest, code: &mut Code) -> Vec<String> {
    let mut rows = vec![
        format!("url: {}", js(&request.url)),
        format!("method: {}", js(&request.method)),
        "dataType: 'text'".to_owned(),
    ];
    let kind = request.header("content-type").map(js);
    let mut plain = request.clone();
    if request.has_body() {
        // jQuery sets its own content type unless contentType says otherwise.
        plain
            .headers
            .retain(|(name, _)| !name.eq_ignore_ascii_case("content-type"));
        rows.push(format!(
            "contentType: {}",
            kind.as_deref().unwrap_or("false")
        ));
    }
    code.nest(|code| {
        let headers = headers(&plain, Place::Browser);
        if !headers.is_empty() {
            rows.push(format!("headers: {}", code.list("{", &headers, "}")));
        }
        match &request.body {
            SnippetBody::None => {}
            SnippetBody::Text(text) => rows.push(format!("data: {}", js_text(text))),
            SnippetBody::Form(fields) => {
                let field = |(name, value): &(String, String)| {
                    format!("{{ name: {}, value: {} }}", js(name), js(value))
                };
                let fields: Vec<_> = fields.iter().map(field).collect();
                rows.push(format!("data: {}", code.list("[", &fields, "]")));
            }
            SnippetBody::Multipart(_) => rows.push("data: form".to_owned()),
            SnippetBody::File(_) => rows.push("data: files[0]".to_owned()),
        }
    });
    if !matches!(request.body, SnippetBody::None | SnippetBody::Form(_)) {
        rows.push("processData: false".to_owned());
    }
    if request.timeout_ms > 0 {
        rows.push(format!("timeout: {}", request.timeout_ms));
    }
    rows
}

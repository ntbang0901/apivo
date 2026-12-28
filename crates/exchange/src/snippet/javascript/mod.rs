//! JavaScript running in a browser, and the parts Node.js writes identically.

pub(super) mod fetch;
pub(super) mod jquery;
pub(super) mod xhr;

use super::{
    code::Code,
    quote::{js, js_text},
    request::{Login, PartContent, SnippetBody, SnippetPart, SnippetRequest},
};

/// Where the code runs decides how to read files and encode base64.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Place {
    Browser,
    Node,
}

pub(super) fn pairs(fields: &[(String, String)]) -> Vec<String> {
    let pair = |(name, value): &(String, String)| format!("[{}, {}]", js(name), js(value));
    fields.iter().map(pair).collect()
}

/// The headers object, with `Authorization` when Basic auth has to be written by hand. Written at the current position
/// of `code`.
pub(super) fn headers(request: &SnippetRequest, place: Place) -> Vec<String> {
    let mut rows: Vec<_> = request
        .headers
        .iter()
        .map(|(name, value)| format!("{}: {}", js(name), js(value)))
        .collect();
    if let Some(login) = &request.login {
        rows.push(format!(
            "'Authorization': 'Basic ' + {}",
            basic(login, place)
        ));
    }
    rows
}

fn basic(login: &Login, place: Place) -> String {
    let pair = js(&login.pair());
    match place {
        Place::Node => format!("Buffer.from({pair}).toString('base64')"),
        Place::Browser if login.pair().is_ascii() => format!("btoa({pair})"),
        // btoa only takes Latin-1, so non-ASCII text has to become UTF-8 bytes first.
        Place::Browser => {
            format!("btoa(String.fromCharCode(...new TextEncoder().encode({pair})))")
        }
    }
}

/// Build the `FormData` built into browsers and Node.js.
pub(super) fn form_data(parts: &[SnippetPart], place: Place, code: &mut Code) {
    if place == Place::Browser && parts.iter().any(SnippetPart::is_file) {
        pick_files(code);
    }
    code.line("const form = new FormData();");
    let mut index = 0;
    for part in parts {
        let name = js(&part.name);
        match &part.content {
            PartContent::Text(value) => code.line(format!("form.append({name}, {});", js(value))),
            PartContent::File {
                path, name: file, ..
            } => {
                let content = match place {
                    Place::Browser => format!("files[{index}]"),
                    Place::Node => {
                        let kind = part.content_type.as_deref().unwrap_or_default();
                        format!(
                            "new Blob([fs.readFileSync({})], {{ type: {} }})",
                            js(path),
                            js(kind)
                        )
                    }
                };
                code.line(format!("form.append({name}, {content}, {});", js(file)));
                index += 1;
            }
        }
    }
}

pub(super) fn pick_files(code: &mut Code) {
    code.line("const { files } = document.querySelector('input[type=\"file\"]');");
}

/// The body expression for libraries that take the browser's native types directly.
pub(super) fn body(request: &SnippetRequest, place: Place, code: &Code) -> Option<String> {
    Some(match &request.body {
        SnippetBody::None => return None,
        SnippetBody::Text(text) => js_text(text),
        SnippetBody::Form(fields) => {
            format!(
                "new URLSearchParams({})",
                code.list("[", &pairs(fields), "]")
            )
        }
        SnippetBody::Multipart(_) => "form".to_owned(),
        SnippetBody::File(path) => match place {
            Place::Browser => "files[0]".to_owned(),
            Place::Node => format!("fs.readFileSync({})", js(path)),
        },
    })
}

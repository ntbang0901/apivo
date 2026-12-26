//! JavaScript chạy trong trình duyệt, và những phần Node.js viết giống hệt.

pub(super) mod fetch;
pub(super) mod jquery;
pub(super) mod xhr;

use super::{
    code::Code,
    quote::{js, js_text},
    request::{Login, PartContent, SnippetBody, SnippetPart, SnippetRequest},
};

/// Nơi code chạy quyết định cách đọc file và cách đổi sang base64.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Place {
    Browser,
    Node,
}

pub(super) fn pairs(fields: &[(String, String)]) -> Vec<String> {
    let pair = |(name, value): &(String, String)| format!("[{}, {}]", js(name), js(value));
    fields.iter().map(pair).collect()
}

/// Object header, kèm `Authorization` khi phải tự viết phần đăng nhập Basic. Viết ở vị trí hiện tại
/// của `code`.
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
        // btoa chỉ nhận chữ Latin-1, chữ có dấu phải đổi sang byte UTF-8 trước.
        Place::Browser => {
            format!("btoa(String.fromCharCode(...new TextEncoder().encode({pair})))")
        }
    }
}

/// Dựng `FormData` có sẵn của trình duyệt và Node.js.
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

/// Biểu thức của body với những thư viện nhận thẳng kiểu có sẵn của trình duyệt.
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

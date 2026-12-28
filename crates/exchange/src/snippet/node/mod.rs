pub(super) mod axios;
pub(super) mod fetch;
pub(super) mod https;
pub(super) mod request;
pub(super) mod unirest;

use super::{
    code::Code,
    form::quoted,
    quote::js,
    request::{Login, PartContent, SnippetPart},
};

fn require(name: &str, code: &mut Code) {
    code.line(format!("const {name} = require('{name}');"));
}

/// The `form-data` package, for libraries that do not take Node.js's native `FormData`.
fn form_package(parts: &[SnippetPart], code: &mut Code) {
    code.line("const form = new FormData();");
    for part in parts {
        let name = js(&part.name);
        let kind = part.content_type.as_deref();
        let kind = kind.map(|kind| format!("contentType: {}", js(kind)));
        code.line(match &part.content {
            PartContent::Text(value) => {
                let options = kind.map_or(String::new(), |kind| format!(", {{ {kind} }}"));
                format!("form.append({name}, {}{options});", js(value))
            }
            PartContent::File {
                path, name: file, ..
            } => {
                let mut options = file_name(file);
                if let Some(kind) = kind {
                    options += &format!(", {kind}");
                }
                format!(
                    "form.append({name}, fs.createReadStream({}), {{ {options} }});",
                    js(path)
                )
            }
        });
    }
}

/// Old versions of `form-data` write the file name into the header as is, so a quote in the name cuts it off.
fn file_name(name: &str) -> String {
    format!("filename: {}", js(&quoted(name)))
}

/// The `user`, `pass` style `auth` option of request and unirest.
fn auth(login: &Login) -> String {
    let mut rows = vec![
        format!("user: {}", js(&login.user())),
        format!("pass: {}", js(login.password())),
    ];
    if login.is("digest") {
        rows.push("sendImmediately: false".to_owned());
    }
    format!("{{ {} }}", rows.join(", "))
}

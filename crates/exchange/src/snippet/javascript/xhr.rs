use super::{super::*, Place, basic, body, form_data, pick_files};
use crate::snippet::{
    option::{INDENT_2, SPACES, TIMEOUT, TRIM},
    quote::js,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "js-xhr",
    language: "JavaScript",
    library: "XMLHttpRequest",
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
    joins_headers: false,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    match &request.body {
        SnippetBody::Multipart(parts) => {
            form_data(parts, Place::Browser, code);
            code.blank();
        }
        SnippetBody::File(_) => {
            pick_files(code);
            code.blank();
        }
        _ => {}
    }
    code.line("const request = new XMLHttpRequest();");
    let (method, url) = (js(&request.method), js(&request.url));
    code.line(format!("request.open({method}, {url});"));
    for (name, value) in &request.headers {
        let (name, value) = (js(name), js(value));
        code.line(format!("request.setRequestHeader({name}, {value});"));
    }
    if let Some(login) = &request.login {
        let basic = basic(login, Place::Browser);
        code.line(format!(
            "request.setRequestHeader('Authorization', 'Basic ' + {basic});"
        ));
    }
    if request.timeout_ms > 0 {
        code.line(format!("request.timeout = {};", request.timeout_ms));
        code.line("request.ontimeout = () => console.error('timeout');");
    }
    code.line("request.onload = () => console.log(request.responseText);");
    code.line("request.onerror = () => console.error('network error');");
    let body = body(request, Place::Browser, code).unwrap_or_default();
    code.line(format!("request.send({body});"));
}

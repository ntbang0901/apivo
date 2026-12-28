use super::{super::*, Place, body, form_data, headers, pick_files};
use crate::snippet::{
    option::{FOLLOW, INDENT_2, SPACES, TIMEOUT, TRIM, toggle},
    quote::js,
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "js-fetch",
    language: "JavaScript",
    library: "fetch",
    highlight: "javascript",
    options: &[ASYNC, SPACES, INDENT_2, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[
        Gap::HeaderLetters,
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

/// Written with `async` and `await`, or with `then`.
pub(in crate::snippet) const ASYNC: OptionSpec = toggle("async", true);

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    prepare(request, code);
    call(request, Place::Browser, chosen.toggle("async"), code);
}

fn prepare(request: &SnippetRequest, code: &mut Code) {
    match &request.body {
        SnippetBody::Multipart(parts) => form_data(parts, Place::Browser, code),
        SnippetBody::File(_) => pick_files(code),
        _ => return,
    }
    code.blank();
}

/// The `fetch` call, the same in browsers and Node.js.
pub(in crate::snippet) fn call(
    request: &SnippetRequest,
    place: Place,
    is_async: bool,
    code: &mut Code,
) {
    let url = js(&request.url);
    if is_async {
        code.block("async function main() {", "}", |code| {
            let options = options(request, place, code);
            code.line(format!("const response = await fetch({url}{options});"));
            code.line("console.log(await response.text());");
        });
        code.blank();
        code.line("main().catch(console.error);");
        return;
    }
    let options = options(request, place, code);
    code.line(format!("fetch({url}{options})"));
    code.nest(|code| {
        code.line(".then((response) => response.text())");
        code.line(".then((text) => console.log(text))");
        code.line(".catch((error) => console.error(error));");
    });
}

/// The second argument of `fetch`, empty when nothing differs from the defaults.
fn options(request: &SnippetRequest, place: Place, code: &mut Code) -> String {
    let mut rows = vec![];
    if !request.is("GET") {
        rows.push(format!("method: {}", js(&request.method)));
    }
    code.nest(|code| {
        let headers = headers(request, place);
        if !headers.is_empty() {
            rows.push(format!("headers: {}", code.list("{", &headers, "}")));
        }
        if let Some(body) = body(request, place, code) {
            rows.push(format!("body: {body}"));
        }
    });
    if !request.follow_redirects {
        rows.push("redirect: 'manual'".to_owned());
    }
    if request.timeout_ms > 0 {
        rows.push(format!(
            "signal: AbortSignal.timeout({})",
            request.timeout_ms
        ));
    }
    if rows.is_empty() {
        return String::new();
    }
    format!(", {}", code.list("{", &rows, "}"))
}

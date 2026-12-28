use super::{super::*, form_package, require};
use crate::snippet::{
    javascript::{Place, body, headers},
    option::{FOLLOW, INDENT_2, SPACES, TIMEOUT, TRIM},
    quote::{js, js_text},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "node-axios",
    language: "Node.js",
    library: "axios",
    highlight: "javascript",
    options: &[SPACES, INDENT_2, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[Gap::HeaderLetters, Gap::Http2],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, _: &Chosen, code: &mut Code) {
    require("axios", code);
    if !request.parts().is_empty() {
        code.line("const FormData = require('form-data');");
    }
    if request.has_files() {
        require("fs", code);
    }
    if !request.verify_tls {
        require("https", code);
    }
    code.blank();
    if let SnippetBody::Multipart(parts) = &request.body {
        form_package(parts, code);
        code.blank();
    }
    code.block("async function main() {", "}", |code| {
        let rows = rows(request, code);
        code.line(format!(
            "const response = await axios.request({});",
            code.list("{", &rows, "}")
        ));
        code.line("console.log(response.data);");
    });
    code.blank();
    code.line("main().catch(console.error);");
}

fn rows(request: &SnippetRequest, code: &mut Code) -> Vec<String> {
    let mut rows = vec![
        format!("method: {}", js(&request.method)),
        format!("url: {}", js(&request.url)),
    ];
    let mut plain = request.clone();
    if let Some(login) = plain.login.take() {
        let (user, password) = (js(&login.user()), js(login.password()));
        rows.push(format!(
            "auth: {{ username: {user}, password: {password} }}"
        ));
    }
    code.nest(|code| {
        let mut headers = headers(&plain, Place::Node);
        if !request.parts().is_empty() {
            headers.push("...form.getHeaders()".to_owned());
        }
        if !headers.is_empty() {
            rows.push(format!("headers: {}", code.list("{", &headers, "}")));
        }
        let data = match &request.body {
            SnippetBody::Text(text) if is_rewritten(text, request) => {
                Some(format!("Buffer.from({})", js_text(text)))
            }
            _ => body(request, Place::Node, code),
        };
        rows.extend(data.map(|data| format!("data: {data}")));
    });
    if !request.follow_redirects {
        rows.push("maxRedirects: 0".to_owned());
    }
    if request.timeout_ms > 0 {
        rows.push(format!("timeout: {}", request.timeout_ms));
    }
    if !request.verify_tls {
        rows.push("httpsAgent: new https.Agent({ rejectUnauthorized: false })".to_owned());
    }
    rows
}

/// For a JSON type axios trims the text and wraps the string in another layer of quotes when it is not JSON.
fn is_rewritten(text: &str, request: &SnippetRequest) -> bool {
    let is_json = |kind: &str| kind.to_lowercase().contains("json");
    request.header("content-type").is_some_and(is_json)
        && (text.trim() != text || serde_json::from_str::<serde::de::IgnoredAny>(text).is_err())
}

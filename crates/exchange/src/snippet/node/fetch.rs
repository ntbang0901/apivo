use super::{super::*, require};
use crate::snippet::{
    javascript::{
        Place,
        fetch::{ASYNC, call},
        form_data,
    },
    option::{FOLLOW, INDENT_2, SPACES, TIMEOUT, TRIM},
};

pub(in crate::snippet) static TARGET: Target = Target {
    id: "node-fetch",
    language: "Node.js",
    library: "fetch",
    highlight: "javascript",
    options: &[ASYNC, SPACES, INDENT_2, FOLLOW, TIMEOUT, TRIM],
    logins: &["basic"],
    lacks: &[
        Gap::HeaderLetters,
        Gap::Http2,
        Gap::BodyOfGet,
        Gap::TextPartType,
    ],
    types_forms: false,
    joins_headers: true,
    write,
};

fn write(request: &SnippetRequest, chosen: &Chosen, code: &mut Code) {
    if request.has_files() {
        require("fs", code);
        code.blank();
    }
    if !request.verify_tls {
        code.line("process.env.NODE_TLS_REJECT_UNAUTHORIZED = '0';");
        code.blank();
    }
    if let SnippetBody::Multipart(parts) = &request.body {
        form_data(parts, Place::Node, code);
        code.blank();
    }
    call(request, Place::Node, chosen.toggle("async"), code);
}

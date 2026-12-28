pub(super) mod curl;
pub(super) mod guzzle;
pub(super) mod pecl;
pub(super) mod request2;

use super::{
    code::Code,
    form::{Multipart, Segment},
    quote::{by_line, php as text},
    request::SnippetRequest,
};

/// A `'name' => 'value'` pair.
fn pair(name: &str, value: &str) -> String {
    format!("{} => {}", text(name), text(value))
}

fn headers(request: &SnippetRequest) -> Vec<String> {
    let headers = request.headers.iter();
    headers.map(|(name, value)| pair(name, value)).collect()
}

fn read(path: &str) -> String {
    format!("file_get_contents({})", text(path))
}

/// The segments of a form, concatenated into one string.
fn joined(form: &Multipart, code: &Code) -> String {
    let mut pieces = vec![];
    for segment in &form.segments {
        match segment {
            Segment::Text(value) => pieces.extend(by_line(value, text)),
            Segment::File(path) => pieces.push(read(path)),
        }
    }
    code.hang(&pieces, " .")
}

pub(super) mod httr;
pub(super) mod rcurl;

use super::{quote::r as text, request::SnippetRequest};

fn headers(request: &SnippetRequest) -> Vec<String> {
    let headers = request.headers.iter();
    headers
        .map(|(name, value)| format!("{} = {}", text(name), text(value)))
        .collect()
}

fn seconds(millis: u32) -> f64 {
    f64::from(millis) / 1000.0
}

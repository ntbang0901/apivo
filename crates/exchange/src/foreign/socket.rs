//! WebSocket in files of other apps: read the address part like an HTTP request, then add the messages.

use s1post_store::{
    Doc, PayloadKind, RequestDoc, SavedMessage, SocketMessage, Tree, WebSocketDoc, new_id,
};

use super::node;

/// A saved message as the file has it. An empty `mime` is guessed from the content.
pub(crate) struct Sample {
    pub name: String,
    pub mime: String,
    pub text: String,
}

/// The scripts of `request` are dropped, as a WebSocket has none. The caller writes the note.
pub(crate) fn socket(request: RequestDoc, samples: Vec<Sample>) -> Tree {
    let messages: Vec<SavedMessage> = samples
        .into_iter()
        .filter(|sample| !sample.text.trim().is_empty())
        .enumerate()
        .map(|(at, sample)| {
            let name = match sample.name.trim() {
                "" => format!("Message {}", at + 1),
                name => name.to_owned(),
            };
            SavedMessage {
                id: new_id(),
                name,
                kind: kind(&sample.mime, &sample.text),
                text: sample.text,
            }
        })
        .collect();
    let first = messages.first().map(|one| SocketMessage {
        kind: one.kind,
        text: one.text.clone(),
    });
    let name = match request.name.trim() {
        "" => "Chưa đặt tên".to_owned(),
        _ => request.name,
    };
    let doc = WebSocketDoc {
        name,
        description: request.description,
        tags: request.tags,
        url: request.url,
        params: request.params,
        path_params: request.path_params,
        headers: request.headers,
        auth: request.auth,
        settings: request.settings,
        message: first.unwrap_or_default(),
        messages,
        ..WebSocketDoc::default()
    };
    node(Doc::WebSocket(Box::new(doc)), vec![])
}

fn kind(mime: &str, text: &str) -> PayloadKind {
    let mime = mime.to_ascii_lowercase();
    // A `Content-Type` header covers every message, and one such as `ping` is not JSON.
    if (mime.is_empty() || mime.ends_with("json")) && text.trim_start().starts_with(['{', '[']) {
        PayloadKind::Json
    } else if mime.ends_with("xml") {
        PayloadKind::Xml
    } else if mime.ends_with("html") {
        PayloadKind::Html
    } else {
        PayloadKind::Text
    }
}

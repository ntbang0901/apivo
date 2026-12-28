//! Find the parts of a collection that s1post reads differently or cannot do yet.

use s1post_core::APP_NAME;
use s1post_model::{BodyMode, Collection, Event, Listen, Node};
use serde_json::Value;

use crate::{Bundle, looks_secret};

/// Separator between the levels in `Note::place`.
const INSIDE: &str = " / ";

pub(super) fn review(collection: &Collection, bundle: &mut Bundle) {
    let mut found = Found::default();
    found.scripts(&collection.name, &collection.events);
    found.auth(
        &collection.name,
        collection
            .auth
            .as_ref()
            .map(|auth| (auth.kind.as_str(), &auth.params)),
    );
    for node in &collection.nodes {
        found.node(node, "");
    }
    for (place, text) in found.notes {
        bundle.note(place, text);
    }
    if let Some(first) = found.credentials.first() {
        let count = found.credentials.len();
        bundle.note(
            first,
            format!(
                "hardcoded passwords or tokens in auth settings: {count}. They will be stored in \
                 workspace files; turn them into secret variables if the workspace goes to Git"
            ),
        );
    }
    let plain: Vec<&str> = collection
        .variables
        .iter()
        .filter(|variable| variable.kind.as_deref() != Some("secret"))
        .filter(|variable| match &variable.value {
            Value::String(text) => is_literal(text) && looks_secret(&variable.key, text),
            _ => false,
        })
        .map(|variable| variable.key.as_str())
        .collect();
    if !plain.is_empty() {
        bundle.note(
            collection.name.clone(),
            format!(
                "variable {} looks like a secret but is a plain variable, so its value will be \
                 stored in workspace files. Click the lock in the variables table to keep it \
                 private",
                plain.join(", ")
            ),
        );
    }
}

/// Auth params holding a password or key. Other names, such as `addTokenTo`, only say how to send.
const SECRET_PARAMS: [&str; 10] = [
    "password",
    "token",
    "accessToken",
    "clientSecret",
    "consumerSecret",
    "tokenSecret",
    "secretKey",
    "secret",
    "privateKey",
    "authKey",
];

#[derive(Default)]
struct Found {
    notes: Vec<(String, String)>,
    /// Places with a password written directly.
    credentials: Vec<String>,
}

impl Found {
    fn node(&mut self, node: &Node, parent: &str) {
        let inside = |name: &str| {
            if parent.is_empty() {
                name.to_owned()
            } else {
                format!("{parent}{INSIDE}{name}")
            }
        };
        match node {
            Node::Folder(folder) => {
                let place = inside(&folder.name);
                self.scripts(&place, &folder.events);
                self.auth(
                    &place,
                    folder
                        .auth
                        .as_ref()
                        .map(|auth| (auth.kind.as_str(), &auth.params)),
                );
                if folder
                    .extra
                    .get("variable")
                    .and_then(Value::as_array)
                    .is_some_and(|list| !list.is_empty())
                {
                    self.note(
                        &place,
                        "variables set on a folder are not supported yet. Move them to the collection",
                    );
                }
                for node in &folder.nodes {
                    self.node(node, &place);
                }
            }
            Node::Item(item) => {
                let place = inside(&item.name);
                self.scripts(&place, &item.events);
                let auth = item.request.auth.as_ref();
                self.auth(&place, auth.map(|auth| (auth.kind.as_str(), &auth.params)));
                if let Some(BodyMode::Other(mode)) = item
                    .request
                    .body
                    .as_ref()
                    .and_then(|body| body.mode.as_ref())
                {
                    self.note(
                        &place,
                        format!(
                            "body type “{mode}” is not supported yet, so this request has no body"
                        ),
                    );
                }
            }
        }
    }

    fn note(&mut self, place: &str, text: impl Into<String>) {
        self.notes.push((place.to_owned(), text.into()));
    }

    fn scripts(&mut self, place: &str, events: &[Event]) {
        for event in events
            .iter()
            .filter(|event| !event.source.trim().is_empty())
        {
            match &event.listen {
                Listen::Other(name) => {
                    self.note(
                        place,
                        format!("scripts that run at “{name}” are not supported by {APP_NAME}, so they were skipped"),
                    );
                }
                _ if event.disabled => {
                    self.note(
                        place,
                        "this script is disabled in the source, so it was not carried over",
                    );
                }
                _ => {}
            }
        }
    }

    fn auth(&mut self, place: &str, auth: Option<(&str, &serde_json::Map<String, Value>)>) {
        let Some((kind, params)) = auth else { return };
        let written = params.iter().any(|(name, value)| {
            // With an API key, `key` is the header name and `value` is the actual key.
            let holds_secret =
                SECRET_PARAMS.contains(&name.as_str()) || (kind == "apikey" && name == "value");
            holds_secret && value.as_str().is_some_and(is_literal)
        });
        if written {
            self.credentials.push(place.to_owned());
        }
    }
}

/// Real text, not an empty field or a `{{variable}}`.
fn is_literal(text: &str) -> bool {
    !text.trim().is_empty() && !text.contains("{{")
}

//! WebSocket items sit next to HTTP requests in the tree, and the item type is chosen on creation.

use anyhow::Result;
use s1post_runner::Redactor;
use s1post_store::{BodyKind, Doc, Entry, RequestDoc, WebSocketDoc};
use serde_json::json;

use crate::{
    args::{ItemType, RequestChange},
    fail::Fail,
    manage::{
        change, find,
        input::Input,
        out::{Out, table},
        space::Space,
        view,
    },
    text::clean,
};

pub fn new_item(
    name: &str,
    kind: Option<ItemType>,
    change: &RequestChange,
    input: &mut Input,
) -> Result<Doc> {
    let name = find::normal(name);
    if kind == Some(ItemType::Websocket) {
        let mut doc = WebSocketDoc {
            name,
            ..WebSocketDoc::default()
        };
        self::change(&mut doc, change, input)?;
        return Ok(Doc::WebSocket(Box::new(doc)));
    }
    let mut doc = RequestDoc {
        name,
        method: "GET".to_owned(),
        ..RequestDoc::default()
    };
    let graphql = kind == Some(ItemType::Graphql);
    if graphql {
        doc.body.kind = BodyKind::GraphQl;
    }
    change::request(&mut doc, change, input)?;
    let has_body = change.body.is_some() || !change.form.is_empty();
    if (has_body || graphql) && change.method.is_none() {
        doc.method = "POST".to_owned();
    }
    Ok(Doc::Request(Box::new(doc)))
}

/// URL, headers, authorization and notes change as on a request, so reuse how requests do it.
pub fn change(doc: &mut WebSocketDoc, change: &RequestChange, input: &mut Input) -> Result<()> {
    let shared = &change.shared;
    let unfit = change.method.is_some()
        || change.body.is_some()
        || change.body_type.is_some()
        || !change.form.is_empty()
        || change.variables.is_some()
        || change.operation_name.is_some()
        || shared.script_before.is_some()
        || shared.script_after.is_some();
    if unfit {
        return Err(Fail::usage("a WebSocket item has no method, body or scripts").into());
    }
    let mut as_request = RequestDoc {
        url: doc.url.clone(),
        params: doc.params.clone(),
        path_params: doc.path_params.clone(),
        headers: doc.headers.clone(),
        description: doc.description.clone(),
        tags: doc.tags.clone(),
        auth: doc.auth.clone(),
        ..RequestDoc::default()
    };
    change::request(&mut as_request, change, input)?;
    doc.url = as_request.url;
    doc.params = as_request.params;
    doc.path_params = as_request.path_params;
    doc.headers = as_request.headers;
    doc.description = as_request.description;
    doc.tags = as_request.tags;
    doc.auth = as_request.auth;
    Ok(())
}

pub fn get(
    space: &Space,
    out: &Out,
    entry: &Entry,
    doc: &WebSocketDoc,
    mask: &Redactor,
) -> Result<()> {
    let mut all = find::view(&space.files, entry);
    let url = mask.url(&doc.url);
    let body = json!({
        "method": "WS",
        "url": url,
        "params": view::fields(mask, &doc.params),
        "pathParams": view::fields(mask, &doc.path_params),
        "headers": view::fields(mask, &doc.headers),
        "auth": view::auth(mask, doc.auth.as_ref()),
        "description": mask.text(&doc.description),
        "tags": doc.tags,
    });
    for (key, value) in body.as_object().into_iter().flatten() {
        all[key] = value.clone();
    }
    out.emit(&all, || {
        let address = find::address(&space.files, &entry.id);
        let mut text = format!("{}\nWS {}\n", clean(&address), clean(&url));
        for (title, key) in [("Param", "params"), ("Header", "headers")] {
            let rows: Vec<Vec<String>> = body[key]
                .as_array()
                .into_iter()
                .flatten()
                .map(|row| {
                    let cell = |key: &str| row[key].as_str().unwrap_or_default().to_owned();
                    vec![format!("  {}", cell("name")), cell("value")]
                })
                .collect();
            if !rows.is_empty() {
                text += &format!("{title}:\n{}", table(&rows));
            }
        }
        if let Some(auth) = &doc.auth {
            text += &format!("Authorization: {}\n", clean(&auth.kind));
        }
        if !doc.description.is_empty() {
            text += &format!("Description:\n{}\n", clean(&mask.text(&doc.description)));
        }
        text
    })
}

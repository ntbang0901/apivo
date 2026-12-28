//! gRPC requests sit next to HTTP requests in the tree. The command line shows and edits the parts they
//! share; composing messages and calling happen in the app.

use anyhow::Result;
use s1post_runner::Redactor;
use s1post_store::{Entry, GrpcDoc, RequestDoc};
use serde_json::{Value, json};

use crate::{
    args::RequestChange,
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

/// URL, metadata, authorization and notes change as on a request, so reuse how requests do it.
pub fn change(doc: &mut GrpcDoc, change: &RequestChange, input: &mut Input) -> Result<()> {
    let shared = &change.shared;
    let unfit = change.method.is_some()
        || !change.param.is_empty()
        || !change.remove_param.is_empty()
        || change.clear_params
        || !change.path_param.is_empty()
        || change.body.is_some()
        || change.body_type.is_some()
        || !change.form.is_empty()
        || change.variables.is_some()
        || change.operation_name.is_some()
        || shared.script_before.is_some()
        || shared.script_after.is_some();
    if unfit {
        return Err(Fail::usage(
            "a gRPC request has no HTTP method, params, body or scripts. Change the method and messages \
             in the app",
        )
        .into());
    }
    let mut as_request = RequestDoc {
        headers: doc.metadata.clone(),
        description: doc.description.clone(),
        tags: doc.tags.clone(),
        auth: doc.auth.clone(),
        ..RequestDoc::default()
    };
    change::request(&mut as_request, change, input)?;
    if let Some(url) = &change.url {
        url.trim().clone_into(&mut doc.url);
    }
    doc.metadata = as_request.headers;
    doc.description = as_request.description;
    doc.tags = as_request.tags;
    doc.auth = as_request.auth;
    Ok(())
}

pub fn get(space: &Space, out: &Out, entry: &Entry, doc: &GrpcDoc, mask: &Redactor) -> Result<()> {
    let mut all = find::view(&space.files, entry);
    let url = mask.url(&doc.url);
    let messages: Vec<Value> = doc
        .messages
        .iter()
        .map(|one| json!({"name": one.name, "text": mask.body(&one.text)}))
        .collect();
    let body = json!({
        "method": "gRPC",
        "url": url,
        "grpcMethod": doc.method,
        "messages": messages,
        "metadata": view::fields(mask, &doc.metadata),
        "auth": view::auth(mask, doc.auth.as_ref()),
        "description": mask.text(&doc.description),
        "tags": doc.tags,
    });
    for (key, value) in body.as_object().into_iter().flatten() {
        all[key] = value.clone();
    }
    out.emit(&all, || {
        let address = find::address(&space.files, &entry.id);
        let mut text = format!("{}\ngRPC {}\n", clean(&address), clean(&url));
        if !doc.method.is_empty() {
            text += &format!("Method: {}\n", clean(&doc.method));
        }
        let rows = body["metadata"].as_array().into_iter().flatten();
        let rows: Vec<Vec<String>> = rows
            .map(|row| {
                let cell = |key: &str| row[key].as_str().unwrap_or_default().to_owned();
                vec![format!("  {}", cell("name")), cell("value")]
            })
            .collect();
        if !rows.is_empty() {
            text += &format!("Metadata:\n{}", table(&rows));
        }
        if let Some(auth) = &doc.auth {
            text += &format!("Authorization: {}\n", clean(&auth.kind));
        }
        for message in &doc.messages {
            let title = format!("Message {}", message.name);
            let content = mask.body(&message.text);
            text += &format!("{}:\n{}\n", clean(title.trim()), clean(&content));
        }
        if !doc.description.is_empty() {
            text += &format!("Description:\n{}\n", clean(&mask.text(&doc.description)));
        }
        text
    })
}

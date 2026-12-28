//! `s1post example`: saved request and response examples.

use anyhow::{Result, bail};
use s1post_runner::reason_phrase;
use s1post_store::{Doc, ExampleDoc, ExampleRequest, ExampleResponse, Kind, RequestDoc, new_id};
use serde_json::{Value, json};

use super::{
    change, find, guard,
    input::Input,
    items,
    out::{Out, table},
    space::Space,
    view,
};
use crate::{
    args::{ExampleChange, ExampleCommand, RequestChange},
    fail::{Code, Fail},
    text::clean,
};

pub async fn run(command: ExampleCommand, space: &mut Space, out: &Out) -> Result<u8> {
    match command {
        ExampleCommand::List { request } => list(space, out, &request)?,
        ExampleCommand::Get { item, show_secrets } => get(space, out, &item, show_secrets)?,
        ExampleCommand::Create {
            request,
            name,
            change,
        } => create(space, out, &request, &name, &change)?,
        ExampleCommand::Update { item, name, change } => update(space, out, &item, name, &change)?,
        ExampleCommand::Delete { item } => {
            let (id, at) = one(space, &item)?;
            let (mut doc, revision) = request(space, &id)?;
            let name = doc.examples[at].name.clone();
            let address = format!("{}/{name}", find::address(&space.files, &id));
            out.confirm(&format!("Delete example \"{address}\"?"))
                .await?;
            let gone = doc.examples.remove(at);
            space
                .files
                .save(&id, Doc::Request(Box::new(doc)), Some(&revision))?;
            out.emit(
                &json!({"deleted": {"id": gone.id, "name": gone.name}}),
                || format!("Deleted example \"{address}\""),
            )?;
        }
    }
    Ok(0)
}

fn request(space: &Space, id: &str) -> Result<(RequestDoc, String)> {
    match items::open(space, id)? {
        (Doc::Request(doc), revision) => Ok((*doc, revision)),
        _ => bail!("this is not a request"),
    }
}

fn request_id(space: &Space, key: &str) -> Result<String> {
    items::id(space, key, &[Kind::Request], "request")
}

/// An example is named by `<request>/<example name>` or its ID. Returns the request ID and the example's position.
fn one(space: &Space, key: &str) -> Result<(String, usize)> {
    for entry in space.files.entries() {
        if let Doc::Request(doc) = entry.doc.as_ref()
            && let Some(at) = doc.examples.iter().position(|one| one.id == key)
        {
            return Ok((entry.id.clone(), at));
        }
    }
    // Example and request names may both contain "/", so try every split.
    let cuts = key.match_indices('/').map(|(at, _)| at);
    let mut found = vec![];
    for cut in cuts {
        let (request_key, name) = (&key[..cut], find::normal(&key[cut + 1..]));
        for entry in find::lookup(&space.files, request_key, &[Kind::Request]) {
            let Doc::Request(doc) = entry.doc.as_ref() else {
                continue;
            };
            let names = doc.examples.iter().enumerate();
            let names = names.filter(|(_, one)| find::normal(&one.name) == name);
            found.extend(names.map(|(at, one)| (entry.id.clone(), at, one.id.clone())));
        }
    }
    match found.len() {
        1 => {
            let (id, at, _) = found.remove(0);
            Ok((id, at))
        }
        0 => Err(Fail::not_found(format!(
            "no example matches \"{key}\". Use the form <request>/<example name>"
        ))
        .into()),
        count => {
            let lines: Vec<_> = found
                .iter()
                .map(|(id, _, example)| {
                    format!(
                        "  {}  (example ID {example})",
                        find::address(&space.files, id)
                    )
                })
                .collect();
            let mut fail = Fail::new(
                Code::Ambiguous,
                format!(
                    "{count} examples match \"{key}\"; use the example ID:\n{}",
                    lines.join("\n")
                ),
            );
            fail.matches = found
                .iter()
                .map(|(id, _, example)| {
                    json!({"id": example, "kind": "example", "path": find::address(&space.files, id)})
                })
                .collect();
            Err(fail.into())
        }
    }
}

fn list(space: &Space, out: &Out, key: &str) -> Result<()> {
    let id = request_id(space, key)?;
    let (doc, _) = request(space, &id)?;
    let all: Vec<Value> = doc
        .examples
        .iter()
        .map(|one| json!({"id": one.id, "name": one.name, "status": one.response.status}))
        .collect();
    if all.is_empty() && !out.json {
        out.note("This request has no examples yet");
        return Ok(());
    }
    let rows: Vec<_> = doc
        .examples
        .iter()
        .map(|one| {
            vec![
                one.response.status.to_string(),
                one.name.clone(),
                one.id.clone(),
            ]
        })
        .collect();
    out.emit(&Value::from(all), || table(&rows))
}

fn get(space: &Space, out: &Out, key: &str, show: bool) -> Result<()> {
    let (id, at) = one(space, key)?;
    let (doc, _) = request(space, &id)?;
    let example = &doc.examples[at];
    let mask = view::mask(show);
    let response = &example.response;
    let request = example.request.as_ref().map(|request| {
        json!({
            "method": request.method,
            "url": mask.url(&request.url),
            "params": view::fields(&mask, &request.params),
            "headers": view::fields(&mask, &request.headers),
            "body": view::body(&mask, &request.body),
        })
    });
    let body = match response.base64 {
        true => response.body.clone(),
        false => mask.body(&response.body),
    };
    let all = json!({
        "id": example.id,
        "name": example.name,
        "request": request,
        "response": {
            "status": response.status,
            "reason": response.reason,
            "headers": view::fields(&mask, &response.headers),
            "body": body,
            "base64": response.base64,
        },
    });
    out.emit(&all, || {
        let reason = match response.reason.as_str() {
            "" => reason_phrase(response.status),
            written => written,
        };
        let mut text = format!(
            "{}/{}\n{} {}\n",
            clean(&find::address(&space.files, &id)),
            clean(&example.name),
            response.status,
            clean(reason)
        );
        for header in response.headers.iter().filter(|one| one.enabled) {
            let value = header.value.as_deref().unwrap_or_default();
            let value = mask.field(&header.name, value);
            text += &format!("{}: {}\n", clean(&header.name), clean(&value));
        }
        if !body.is_empty() {
            text += &format!("\n{}\n", clean(&body));
        }
        text
    })
}

fn save(space: &mut Space, out: &Out, id: &str, doc: RequestDoc, revision: &str) -> Result<()> {
    let doc = Doc::Request(Box::new(doc));
    let said = guard::check(space, id, &doc)?;
    space.files.save(id, doc, Some(revision))?;
    guard::remind(out, said);
    Ok(())
}

/// The request as saved, so the example still says what this response answered.
fn snapshot(doc: &RequestDoc) -> ExampleRequest {
    ExampleRequest {
        method: doc.method.clone(),
        url: doc.url.clone(),
        params: doc.params.clone(),
        path_params: doc.path_params.clone(),
        headers: doc.headers.clone(),
        body: doc.body.clone(),
    }
}

/// Edits the request part of an example by the exact rules of `request update`, secret refusal included.
fn request_part(
    start: ExampleRequest,
    change: &ExampleChange,
    input: &mut Input,
) -> Result<ExampleRequest> {
    let typed = RequestChange {
        url: change.url.clone(),
        method: change.method.clone(),
        header: change.request_header.clone(),
        param: change.request_param.clone(),
        body: change.request_body.clone(),
        ..RequestChange::default()
    };
    let mut doc = RequestDoc {
        method: start.method,
        url: start.url,
        params: start.params,
        path_params: start.path_params,
        headers: start.headers,
        body: start.body,
        ..RequestDoc::default()
    };
    change::request(&mut doc, &typed, input)?;
    Ok(snapshot(&doc))
}

fn apply(
    example: &mut ExampleDoc,
    change: &ExampleChange,
    saved: &RequestDoc,
    input: &mut Input,
) -> Result<()> {
    let edits_request = change.url.is_some()
        || change.method.is_some()
        || change.request_body.is_some()
        || !change.request_header.is_empty()
        || !change.request_param.is_empty();
    if edits_request {
        let start = example.request.take().unwrap_or_else(|| snapshot(saved));
        example.request = Some(request_part(start, change, input)?);
    }
    if let Some(status) = change.status {
        example.response.status = status;
        example.response.reason = String::new();
    }
    if let Some(reason) = &change.status_text {
        example.response.reason = reason.trim().to_owned();
    }
    if change.clear_request {
        example.request = None;
    }
    change::set_headers(&mut example.response.headers, &change.header)?;
    if let Some(text) = &change.body {
        example.response.body = input.read(text)?;
        example.response.base64 = false;
        example.response.cut = false;
    }
    Ok(())
}

/// Examples are addressed by name, so an empty or duplicate name can no longer be addressed.
fn free_name(examples: &[ExampleDoc], name: &str) -> Result<String> {
    let name = find::normal(name);
    if name.is_empty() {
        return Err(Fail::usage("the name cannot be empty").into());
    }
    if examples.iter().any(|one| find::normal(&one.name) == name) {
        let message = format!("this request already has an example named \"{name}\"");
        return Err(Fail::new(Code::Conflict, message).into());
    }
    Ok(name)
}

fn create(
    space: &mut Space,
    out: &Out,
    key: &str,
    name: &str,
    change: &ExampleChange,
) -> Result<()> {
    let id = request_id(space, key)?;
    let (mut doc, revision) = request(space, &id)?;
    let name = free_name(&doc.examples, name)?;
    let mut example = ExampleDoc {
        id: new_id(),
        name,
        request: Some(snapshot(&doc)),
        response: ExampleResponse {
            status: 200,
            ..ExampleResponse::default()
        },
        ..ExampleDoc::default()
    };
    apply(
        &mut example,
        change,
        &doc,
        &mut Input::new(space.files.root()),
    )?;
    let made = json!({"id": example.id, "name": example.name, "status": example.response.status});
    let address = format!("{}/{}", find::address(&space.files, &id), example.name);
    doc.examples.push(example);
    save(space, out, &id, doc, &revision)?;
    out.emit(&made, || format!("Added example {address}"))
}

fn update(
    space: &mut Space,
    out: &Out,
    key: &str,
    name: Option<String>,
    change: &ExampleChange,
) -> Result<()> {
    let (id, at) = one(space, key)?;
    let (mut doc, revision) = request(space, &id)?;
    let before = doc.examples[at].clone();
    if let Some(name) = name.filter(|name| find::normal(name) != find::normal(&before.name)) {
        doc.examples[at].name = free_name(&doc.examples, &name)?;
    }
    if change.copy_request {
        doc.examples[at].request = Some(snapshot(&doc));
    }
    let mut example = doc.examples[at].clone();
    apply(
        &mut example,
        change,
        &doc,
        &mut Input::new(space.files.root()),
    )?;
    doc.examples[at] = example;
    let changed = before != doc.examples[at];
    let example = &doc.examples[at];
    let all = json!({"id": example.id, "name": example.name, "changed": changed});
    let address = format!("{}/{}", find::address(&space.files, &id), example.name);
    if changed {
        save(space, out, &id, doc, &revision)?;
    }
    out.emit(&all, || match changed {
        true => format!("Updated example {address}"),
        false => format!("{address} is already up to date; nothing to write"),
    })
}

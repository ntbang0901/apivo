use std::sync::Arc;

use s1post_store::{AuthDoc, BodyDoc, Doc, Field, Scripts, Tree};
use serde_json::Value;

use super::place;

/// Visit every item, parents before children, with its location for notes.
pub(crate) fn each_doc(tree: &mut Tree, look: &mut dyn FnMut(&str, &mut Doc)) {
    fn go(tree: &mut Tree, at: &str, look: &mut dyn FnMut(&str, &mut Doc)) {
        look(at, Arc::make_mut(&mut tree.doc));
        for child in &mut tree.children {
            let at = place(at, child.doc.name());
            go(child, &at, look);
        }
    }
    let name = tree.doc.name().to_owned();
    look(&name, Arc::make_mut(&mut tree.doc));
    for child in &mut tree.children {
        let at = child.doc.name().to_owned();
        go(child, &at, look);
    }
}

/// The two scripts of an item, for kinds that have scripts.
pub(crate) fn each_script(doc: &mut Doc, change: &mut dyn FnMut(&mut String)) {
    let scripts: &mut Scripts = match doc {
        Doc::Collection(doc) => &mut doc.scripts,
        Doc::Folder(doc) => &mut doc.scripts,
        Doc::Request(doc) => &mut doc.scripts,
        Doc::Environment(_) | Doc::Dataset(_) | Doc::WebSocket(_) | Doc::Grpc(_) | Doc::Mock(_) => {
            return;
        }
    };
    change(&mut scripts.before_request);
    change(&mut scripts.after_response);
}

/// Every text field of an item where a variable can appear. Not names, descriptions or scripts.
pub(crate) fn each_text(doc: &mut Doc, change: &mut dyn FnMut(&mut String)) {
    match doc {
        Doc::Collection(doc) => {
            fields(&mut doc.headers, change);
            auth(doc.auth.as_mut(), change);
            for variable in &mut doc.variables {
                if let Some(Value::String(text)) = &mut variable.value {
                    change(text);
                }
            }
        }
        Doc::Folder(doc) => {
            fields(&mut doc.headers, change);
            auth(doc.auth.as_mut(), change);
        }
        Doc::Request(doc) => {
            change(&mut doc.url);
            fields(&mut doc.params, change);
            fields(&mut doc.path_params, change);
            fields(&mut doc.headers, change);
            auth(doc.auth.as_mut(), change);
            body(&mut doc.body, change);
            for saved in &mut doc.saved_bodies {
                body(&mut saved.body, change);
            }
        }
        Doc::WebSocket(doc) => {
            change(&mut doc.url);
            fields(&mut doc.params, change);
            fields(&mut doc.path_params, change);
            fields(&mut doc.headers, change);
            auth(doc.auth.as_mut(), change);
            change(&mut doc.message.text);
            for saved in &mut doc.messages {
                change(&mut saved.text);
            }
            doc.connection.protocols.iter_mut().for_each(&mut *change);
        }
        Doc::Grpc(doc) => {
            change(&mut doc.url);
            fields(&mut doc.metadata, change);
            auth(doc.auth.as_mut(), change);
            for message in &mut doc.messages {
                change(&mut message.text);
            }
        }
        Doc::Environment(doc) => {
            for variable in &mut doc.variables {
                if let Some(Value::String(text)) = &mut variable.value {
                    change(text);
                }
            }
        }
        Doc::Dataset(_) | Doc::Mock(_) => {}
    }
}

fn fields(fields: &mut [Field], change: &mut dyn FnMut(&mut String)) {
    for field in fields {
        change(&mut field.name);
        if let Some(value) = &mut field.value {
            change(value);
        }
    }
}

fn auth(auth: Option<&mut AuthDoc>, change: &mut dyn FnMut(&mut String)) {
    for value in auth.into_iter().flat_map(|auth| auth.params.values_mut()) {
        strings(value, change);
    }
}

fn strings(value: &mut Value, change: &mut dyn FnMut(&mut String)) {
    match value {
        Value::String(text) => change(text),
        Value::Array(list) => list.iter_mut().for_each(|one| strings(one, change)),
        Value::Object(map) => map.values_mut().for_each(|one| strings(one, change)),
        _ => {}
    }
}

fn body(body: &mut BodyDoc, change: &mut dyn FnMut(&mut String)) {
    change(&mut body.text);
    change(&mut body.query);
    change(&mut body.variables);
    change(&mut body.file);
    fields(&mut body.form, change);
    for part in &mut body.parts {
        change(&mut part.name);
        change(&mut part.value);
        part.files.iter_mut().for_each(&mut *change);
    }
}

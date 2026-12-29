//! Converting between the app's stored form and the collection format the engine runs.

mod body;
mod check;
mod example;
mod fields;
mod request;
mod settings;

pub use check::{
    CheckNote, describe as describe_check, script as check_script, split as split_checks,
};
pub use settings::to_model as settings_to_model;

use std::sync::Arc;

use s1post_core::{Scope, Variable};
use s1post_model::{CallDef, Collection, Event, Extra, Folder, Item, Listen, Node};
use serde_json::{Map, Value};

use crate::{
    CheckDoc, CollectionDoc, Doc, EnvironmentDoc, ExampleDoc, Field, FolderDoc, GrpcDoc,
    RequestDoc, Scripts, Tree, VariableDoc, tree::new_id,
};
use fields::{auth_from_model, auth_to_model, describe, description, own_headers_over};

/// Where to keep what the collection format has but the app has no field for yet, so exporting
/// loses nothing.
const POSTMAN: &str = "postman";
const REQUEST: &str = "request";

/// Builds the collection the engine runs or that gets exported. Headers set on a collection or
/// folder are written into each request, because the collection format has no such notion.
pub fn collection_to_model(tree: &Tree) -> Collection {
    let Doc::Collection(doc) = tree.doc.as_ref() else {
        // Running a single folder or request still needs a collection around it.
        return Collection {
            name: tree.doc.name().to_owned(),
            nodes: node(tree, &[]).into_iter().collect(),
            ..Collection::default()
        };
    };
    Collection {
        id: Some(tree.id.clone()),
        name: doc.name.clone(),
        description: describe(&doc.description),
        nodes: nodes(&tree.children, &doc.headers),
        events: events(&doc.scripts, &doc.checks, &[]),
        variables: doc.variables.iter().map(variable_to_model).collect(),
        auth: doc.auth.as_ref().map(auth_to_model),
        settings: settings::to_model(&doc.settings),
        extra: extra(&doc.extra),
    }
}

fn nodes(children: &[Tree], headers: &[Field]) -> Vec<Node> {
    children
        .iter()
        .filter_map(|child| node(child, headers))
        .collect()
}

fn node(tree: &Tree, inherited: &[Field]) -> Option<Node> {
    match tree.doc.as_ref() {
        Doc::Folder(doc) => {
            let headers = own_headers_over(inherited, &doc.headers);
            Some(Node::Folder(Folder {
                id: Some(tree.id.clone()),
                name: doc.name.clone(),
                description: describe(&doc.description),
                nodes: nodes(&tree.children, &headers),
                events: events(&doc.scripts, &doc.checks, &[]),
                auth: doc.auth.as_ref().map(auth_to_model),
                settings: settings::to_model(&doc.settings),
                extra: extra(&doc.extra),
            }))
        }
        Doc::Request(doc) => Some(Node::Item(Box::new(item(&tree.id, doc, inherited)))),
        Doc::Collection(_) | Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => None,
        Doc::Grpc(doc) => Some(Node::Item(Box::new(call(&tree.id, doc, inherited)))),
        Doc::WebSocket(_) => None,
    }
}

fn item(id: &str, doc: &RequestDoc, inherited: &[Field]) -> Item {
    let mut extra = extra(&doc.extra);
    let mut request = request::to_model(doc, inherited);
    // The request description is read from here, not from the outer level.
    request.description = describe(&doc.description);
    if let Some(Value::Object(rest)) = extra.shift_remove(REQUEST) {
        request::put_back(&mut request, rest);
    }
    Item {
        id: Some(id.to_owned()),
        name: doc.name.clone(),
        description: None,
        request,
        events: events(&doc.scripts, &doc.checks, &doc.examples),
        settings: settings::to_model(&doc.settings),
        responses: doc.examples.iter().map(example::to_model).collect(),
        extra,
        call: None,
    }
}

/// A gRPC item: address, metadata and authorization travel like a request's, the rest lives in
/// `CallDef`.
fn call(id: &str, doc: &GrpcDoc, inherited: &[Field]) -> Item {
    let carrier = RequestDoc {
        name: doc.name.clone(),
        method: "POST".into(),
        url: doc.url.clone(),
        headers: doc.metadata.clone(),
        auth: doc.auth.clone(),
        settings: doc.settings.clone(),
        ..RequestDoc::default()
    };
    let mut kept = doc.clone();
    let raw = std::mem::take(&mut kept.messages);
    // Already travels with the request.
    (kept.url, kept.metadata, kept.auth) = Default::default();
    (kept.description, kept.tags) = Default::default();
    Item {
        call: Some(CallDef {
            kind: "grpc".into(),
            doc: serde_json::to_value(kept).unwrap_or_default(),
            raw: raw.into_iter().map(|message| message.text).collect(),
        }),
        ..item(id, &carrier, inherited)
    }
}

/// The part of the collection format `RequestDoc` has no room for, including keys inside `request`.
fn item_extra(item: &Item) -> Extra {
    let mut extra = item.extra.clone();
    let rest = request::leftovers(&item.request);
    if !rest.is_empty() {
        extra.insert(REQUEST.into(), rest.into());
    }
    extra
}

/// Reads a collection file. Items without an ID get a new one.
pub fn collection_from_model(collection: &Collection) -> Tree {
    let (scripts, checks) = read_scripts(&collection.events, &[]);
    let doc = CollectionDoc {
        name: collection.name.clone(),
        description: description(collection.description.as_ref()),
        auth: collection.auth.as_ref().map(auth_from_model),
        scripts,
        checks,
        variables: collection
            .variables
            .iter()
            .map(variable_from_model)
            .collect(),
        settings: settings::from_model(&collection.settings),
        extra: keep(&collection.extra),
        ..CollectionDoc::default()
    };
    Tree {
        id: collection.id.clone().unwrap_or_else(new_id),
        doc: Arc::new(Doc::Collection(doc)),
        children: collection.nodes.iter().map(tree_from_node).collect(),
    }
}

fn tree_from_node(node: &Node) -> Tree {
    match node {
        Node::Folder(folder) => {
            let (scripts, checks) = read_scripts(&folder.events, &[]);
            Tree {
                id: folder.id.clone().unwrap_or_else(new_id),
                doc: Arc::new(Doc::Folder(FolderDoc {
                    name: folder.name.clone(),
                    description: description(folder.description.as_ref()),
                    auth: folder.auth.as_ref().map(auth_from_model),
                    scripts,
                    checks,
                    settings: settings::from_model(&folder.settings),
                    extra: keep(&folder.extra),
                    ..FolderDoc::default()
                })),
                children: folder.nodes.iter().map(tree_from_node).collect(),
            }
        }
        Node::Item(item) => {
            let examples: Vec<ExampleDoc> =
                item.responses.iter().map(example::from_model).collect();
            let (scripts, checks) = read_scripts(&item.events, &examples);
            Tree {
                id: item.id.clone().unwrap_or_else(new_id),
                doc: Arc::new(Doc::Request(Box::new(RequestDoc {
                    name: item.name.clone(),
                    description: description(
                        item.request
                            .description
                            .as_ref()
                            .or(item.description.as_ref()),
                    ),
                    scripts,
                    checks,
                    settings: settings::from_model(&item.settings),
                    examples,
                    extra: keep(&item_extra(item)),
                    ..request::from_model(&item.request)
                }))),
                children: vec![],
            }
        }
    }
}

/// An environment in the form the engine uses.
pub fn scope_from_environment(id: Option<&str>, doc: &EnvironmentDoc) -> Scope {
    Scope {
        id: id.map(str::to_owned),
        name: Some(doc.name.clone()),
        values: doc.variables.iter().map(variable_to_model).collect(),
        extra: extra(&doc.extra),
        former: Default::default(),
    }
}

pub fn environment_from_scope(scope: &Scope) -> EnvironmentDoc {
    EnvironmentDoc {
        name: scope.name.clone().unwrap_or_default(),
        variables: scope.values.iter().map(variable_from_model).collect(),
        extra: keep(&scope.extra),
        ..EnvironmentDoc::default()
    }
}

fn variable_to_model(doc: &VariableDoc) -> Variable {
    let mut extra = Map::new();
    if !doc.description.is_empty() {
        extra.insert("description".into(), doc.description.clone().into());
    }
    Variable {
        key: doc.name.clone(),
        value: doc.value.clone().unwrap_or_else(|| "".into()),
        kind: doc.secret.then(|| "secret".to_owned()),
        disabled: !doc.enabled,
        extra,
    }
}

fn variable_from_model(variable: &Variable) -> VariableDoc {
    VariableDoc {
        name: variable.key.clone(),
        value: Some(variable.value.clone()),
        description: description(variable.extra.get("description")),
        secret: variable.kind.as_deref() == Some("secret"),
        enabled: !variable.disabled,
    }
}

/// The check table's code goes right after the after-response script, in the same script.
fn events(scripts: &Scripts, checks: &[CheckDoc], examples: &[ExampleDoc]) -> Vec<Event> {
    [
        (Listen::PreRequest, scripts.before_request.clone()),
        (
            Listen::Test,
            check::with_checks(&scripts.after_response, checks, examples),
        ),
    ]
    .into_iter()
    .filter(|(_, source)| !source.trim().is_empty())
    .map(|(listen, source)| Event {
        listen,
        source,
        disabled: false,
        extra: Extra::new(),
    })
    .collect()
}

/// The code the check table generated is turned back into a table, as long as it is untouched.
fn read_scripts(events: &[Event], examples: &[ExampleDoc]) -> (Scripts, Vec<CheckDoc>) {
    let mut scripts = scripts(events);
    let Some((user, checks)) = check::split(&scripts.after_response, examples) else {
        return (scripts, vec![]);
    };
    scripts.after_response = user;
    (scripts, checks)
}

/// The scripts and check table of a request that [`collection_to_model`] merged into `events`.
/// `responses` are that request's examples.
pub fn split_events(events: &[Event], responses: &[Value]) -> (Scripts, Vec<CheckDoc>) {
    let examples: Vec<ExampleDoc> = responses.iter().map(example::from_model).collect();
    read_scripts(events, &examples)
}

/// The test names the check tables in `events` will report, each with its row's key.
pub fn check_reported(events: &[Event], responses: &[Value]) -> Vec<(String, String)> {
    let after = events.iter().filter(|event| event.listen == Listen::Test);
    let rows = after.flat_map(|event| {
        let examples: Vec<ExampleDoc> = match check::needs_examples(&event.source) {
            true => responses.iter().map(example::from_model).collect(),
            false => vec![],
        };
        check::reported(&event.source, &examples)
    });
    rows.collect()
}

/// Old files can have several scripts for the same moment; they run one after another, so joining
/// them is the same.
fn scripts(events: &[Event]) -> Scripts {
    let joined = |wanted: Listen| {
        let sources: Vec<&str> = events
            .iter()
            .filter(|event| !event.disabled && event.listen == wanted)
            .map(|event| event.source.as_str())
            .filter(|source| !source.trim().is_empty())
            .collect();
        sources.join("\n")
    };
    Scripts {
        before_request: joined(Listen::PreRequest),
        after_response: joined(Listen::Test),
    }
}

fn keep(extra: &Extra) -> Map<String, Value> {
    let mut kept = Map::new();
    if !extra.is_empty() {
        kept.insert(POSTMAN.into(), extra.clone().into());
    }
    kept
}

fn extra(kept: &Map<String, Value>) -> Extra {
    kept.get(POSTMAN)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

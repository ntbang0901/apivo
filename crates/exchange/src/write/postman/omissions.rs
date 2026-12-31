//! What apivo has that Postman files cannot hold.

use apivo_core::Auth;
use apivo_oauth::missing_in_postman;
use apivo_store::{AuthDoc, Doc, EnvironmentDoc, GLOBALS, RequestDoc, Tree, UrlRules, VariableDoc};
use serde_json::{Map, Value};

use super::adapt::vault_names;
use crate::{
    own_syntax,
    write::{Environment, Omission, OmissionNote, attached},
};

pub(super) fn of_tree(tree: &Tree, found: &mut Vec<Omission>) {
    tree.visit(&mut |one| {
        push(&one.id, of_doc(&one.doc), found);
    });
}

pub(super) fn of_environment(
    environment: &Environment,
    base: Option<&str>,
    found: &mut Vec<Omission>,
) {
    let doc = &environment.doc;
    let mut notes = vec![];
    if let Some(base) = base {
        notes.push(OmissionNote::InheritsFrom { base: base.into() });
    }
    if doc.careful || doc.confirm_changes || !doc.color.is_empty() {
        notes.push(OmissionNote::EnvironmentLook);
    }
    if !doc.description.is_empty() {
        notes.push(OmissionNote::EnvironmentDescription);
    }
    notes.extend(of_scope(doc));
    push(&environment.id, notes, found);
}

pub(super) fn of_globals(doc: &EnvironmentDoc, found: &mut Vec<Omission>) {
    push(GLOBALS, of_scope(doc), found);
}

fn push(item: &str, notes: Vec<OmissionNote>, found: &mut Vec<Omission>) {
    found.extend(notes.into_iter().map(|note| Omission {
        item: item.to_owned(),
        note,
    }));
}

/// What sits in the variables of an environment or the globals.
fn of_scope(doc: &EnvironmentDoc) -> Vec<OmissionNote> {
    let value = serde_json::to_value(doc).unwrap_or_default();
    let mut notes = vec![];
    notes.extend(syntax_note(&value));
    notes.extend(pointer_note(&doc.variables));
    notes.extend(vault_note(&value));
    notes.extend(unknown_keys(&doc.extra));
    notes
}

/// Secret variables pointing into the vault keep their name and are left empty, unlike `{{vault:…}}` written in text.
fn pointer_note(variables: &[VariableDoc]) -> Option<OmissionNote> {
    let pointers: Vec<String> = variables
        .iter()
        .filter(|variable| variable.secret)
        .filter_map(|variable| {
            let item = variable.vault_item()?;
            Some(format!("{} ← {item}", variable.name))
        })
        .collect();
    (!pointers.is_empty()).then(|| OmissionNote::VaultPointers {
        names: pointers.join(", "),
    })
}

fn of_doc(doc: &Doc) -> Vec<OmissionNote> {
    let mut notes = vec![];
    let own_proxy = match doc {
        Doc::Collection(doc) => doc.settings.proxy.is_some(),
        Doc::Folder(doc) => doc.settings.proxy.is_some(),
        Doc::Request(doc) => doc.settings.proxy.is_some(),
        Doc::WebSocket(_) | Doc::Grpc(_) | Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => {
            false
        }
    };
    if own_proxy {
        notes.push(OmissionNote::OwnProxy);
    }
    let (headers, tags, auth, extra) = match doc {
        Doc::Collection(doc) => {
            if !doc.status.is_empty() {
                notes.push(OmissionNote::Status {
                    status: doc.status.clone(),
                });
            }
            if !doc.runs.is_empty() {
                let names: Vec<&str> = doc.runs.iter().map(|run| run.name.as_str()).collect();
                notes.push(OmissionNote::SavedRuns {
                    names: names.join(", "),
                });
            }
            if !doc.environments.is_empty() {
                notes.push(OmissionNote::AttachedEnvironments);
            }
            (&doc.headers[..], &doc.tags, &doc.auth, &doc.extra)
        }
        Doc::Folder(doc) => (&doc.headers[..], &doc.tags, &doc.auth, &doc.extra),
        Doc::Request(doc) => {
            of_request(doc, &mut notes);
            (&[][..], &doc.tags, &doc.auth, &doc.extra)
        }
        Doc::WebSocket(_) | Doc::Grpc(_) => {
            return vec![OmissionNote::ItemNotWritten {
                kind: doc.kind().title().into(),
            }];
        }
        Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => return notes,
    };
    if !headers.is_empty() {
        notes.push(OmissionNote::SharedHeaders);
    }
    if !tags.is_empty() {
        notes.push(OmissionNote::Tags {
            names: tags.join(", "),
        });
    }
    notes.extend(auth.as_ref().and_then(auth_note));
    if doc
        .common()
        .is_some_and(|common| common.settings.url_rules == Some(UrlRules::Old))
    {
        notes.push(OmissionNote::OldUrlRules);
    }
    let value = serde_json::to_value(doc).unwrap_or_default();
    notes.extend(syntax_note(&value));
    if let Doc::Collection(doc) = doc {
        notes.extend(pointer_note(&doc.variables));
    }
    notes.extend(vault_note(&value));
    notes.extend(unknown_keys(extra));
    notes
}

fn of_request(doc: &RequestDoc, notes: &mut Vec<OmissionNote>) {
    if doc.link.is_some() {
        notes.push(OmissionNote::Link);
    }
    if !doc.saved_bodies.is_empty() {
        let count = doc.saved_bodies.len().try_into().unwrap_or(u32::MAX);
        notes.push(OmissionNote::SavedBodies { count });
    }
    if doc.examples.iter().any(|example| example.baseline) {
        notes.push(OmissionNote::Baseline);
    }
    for path in attached(&doc.body) {
        notes.push(OmissionNote::Attachment { path: path.into() });
    }
}

fn auth_note(auth: &AuthDoc) -> Option<OmissionNote> {
    let auth = Auth {
        kind: auth.kind.clone(),
        params: auth.params.clone(),
    };
    let reason = missing_in_postman(&auth)?.to_owned();
    Some(OmissionNote::PostmanAuth {
        kind: auth.kind,
        reason,
    })
}

fn syntax_note(doc: &Value) -> Option<OmissionNote> {
    let found: Vec<String> = own_syntax(doc)
        .iter()
        .filter(|name| !name.starts_with("vault:"))
        .map(|name| format!("{{{{{name}}}}}"))
        .collect();
    (!found.is_empty()).then(|| OmissionNote::OwnSyntax {
        names: found.join(", "),
    })
}

fn vault_note(doc: &Value) -> Option<OmissionNote> {
    let mut doc = doc.clone();
    if let Some(variables) = doc.get_mut("variables").and_then(Value::as_array_mut) {
        variables.retain(|variable| variable.get("secret") != Some(&Value::Bool(true)));
    }
    let names: Vec<String> = vault_names(&doc).into_iter().collect();
    (!names.is_empty()).then(|| OmissionNote::VaultInText {
        names: names.join(", "),
    })
}

/// Keys the user added to the YAML file by hand. `postman` holds what was read from Postman and is written back.
fn unknown_keys(extra: &Map<String, Value>) -> Option<OmissionNote> {
    let keys: Vec<&str> = extra
        .keys()
        // The record of the specification is about this app alone, so nothing is lost without it.
        .filter(|key| *key != "postman" && *key != apivo_store::SPEC_KEY)
        .map(String::as_str)
        .collect();
    (!keys.is_empty()).then(|| OmissionNote::UnknownKeys {
        names: keys.join(", "),
    })
}

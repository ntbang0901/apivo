//! Turn what Postman lacks into the closest thing, then build the JSON.

use std::{collections::BTreeSet, sync::Arc};

use s1post_model::PROXY_KEY;
use s1post_store::{AuthDoc, Doc, EnvironmentDoc, Tree, VariableDoc, collection_to_model};
use serde_json::{Map, Value};

const VAULT: &str = "{{vault:";
/// Variable name standing in for a vault entry. Postman reserves `{{vault:…}}` for its own vault.
const VAULT_VARIABLE: &str = "vault-";
/// Keys holding text that is never substituted when sending, so `{{vault:…}}` there is just text.
const NEVER_SENT: [&str; 3] = ["scripts", "description", "examples"];

pub(super) fn collection(tree: &Tree) -> Value {
    let mut vault = BTreeSet::new();
    let mut tree = node(tree, &mut vault);
    if let Doc::Collection(doc) = Arc::make_mut(&mut tree.doc) {
        add_vault(&mut doc.variables, vault);
    }
    let mut value = collection_to_model(&tree).to_value();
    fill_headers(&mut value);
    mark_secrets(&mut value);
    drop_invalid(&mut value);
    value
}

pub(super) fn environment(doc: &EnvironmentDoc) -> EnvironmentDoc {
    let mut doc = doc.clone();
    blank_pointers(&mut doc.variables);
    let mut vault = BTreeSet::new();
    for variable in &mut doc.variables {
        if let Some(value) = &mut variable.value {
            rewrite(value, &mut vault);
        }
    }
    add_vault(&mut doc.variables, vault);
    doc
}

fn node(tree: &Tree, vault: &mut BTreeSet<String>) -> Tree {
    let mut doc = (*tree.doc).clone();
    if let Some(common) = doc.common_mut() {
        common.settings.url_rules = None;
    }
    match &mut doc {
        Doc::Collection(doc) => {
            replace_auth(&mut doc.auth);
            blank_pointers(&mut doc.variables);
        }
        Doc::Folder(doc) => replace_auth(&mut doc.auth),
        Doc::Request(doc) => replace_auth(&mut doc.auth),
        Doc::WebSocket(_) | Doc::Grpc(_) | Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => {
        }
    }
    if let Ok(mut value) = serde_json::to_value(&doc) {
        let mut here = BTreeSet::new();
        rewrite(&mut value, &mut here);
        // Only rebuild the item when some text really changed.
        if !here.is_empty()
            && let Ok(changed) = serde_json::from_value(value)
        {
            doc = changed;
        }
        vault.extend(here);
    }
    Tree {
        id: tree.id.clone(),
        doc: Arc::new(doc),
        // Drop items Postman cannot hold right here, so vault variables only they use do not linger.
        children: tree
            .children
            .iter()
            .filter(|child| !matches!(*child.doc, Doc::WebSocket(_) | Doc::Grpc(_)))
            .map(|child| node(child, vault))
            .collect(),
    }
}

fn replace_auth(auth: &mut Option<AuthDoc>) {
    let Some(auth) = auth else {
        return;
    };
    match auth.kind.as_str() {
        // Left empty the request would take the parent's auth again, sending the wrong key.
        "loginRequest" => {
            *auth = AuthDoc {
                kind: "none".into(),
                params: Map::new(),
            }
        }
        "awsv4" => {
            auth.params.shift_remove("profile");
        }
        _ => {}
    }
}

/// Secret variables pointing into the vault: that pointer means nothing in another app.
fn blank_pointers(variables: &mut [VariableDoc]) {
    for variable in variables {
        if variable.secret && variable.vault_item().is_some() {
            variable.value = None;
        }
    }
}

fn rewrite(value: &mut Value, vault: &mut BTreeSet<String>) {
    match value {
        Value::String(text) if text.contains(VAULT) => {
            let names = text.split(VAULT).skip(1);
            let names = names.filter_map(|rest| Some(rest.split_once("}}")?.0.to_owned()));
            vault.extend(names);
            *text = text.replace(VAULT, &format!("{{{{{VAULT_VARIABLE}"));
        }
        Value::Array(items) => items.iter_mut().for_each(|item| rewrite(item, vault)),
        Value::Object(map) => map
            .iter_mut()
            .filter(|(key, _)| !NEVER_SENT.contains(&key.as_str()))
            .for_each(|(_, value)| rewrite(value, vault)),
        _ => {}
    }
}

/// Names of the vault entries this item uses when sending.
pub(super) fn vault_names(doc: &Value) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    rewrite(&mut doc.clone(), &mut names);
    names
}

fn add_vault(variables: &mut Vec<VariableDoc>, vault: BTreeSet<String>) {
    for name in vault {
        let name = format!("{VAULT_VARIABLE}{name}");
        if variables.iter().all(|variable| variable.name != name) {
            variables.push(VariableDoc {
                value: None,
                secret: true,
                ..VariableDoc::new(name, "")
            });
        }
    }
}

/// Some tools or v1 files leave `"version": null`, `"variable": null` or
/// `"protocolProfileBehavior": []`. They carry nothing and the schema rejects them.
fn drop_invalid(value: &mut Value) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(drop_invalid),
        Value::Object(map) => {
            for key in ["version", "variable"] {
                if map.get(key).is_some_and(Value::is_null) {
                    map.shift_remove(key);
                }
            }
            let is_empty = match map.get_mut("protocolProfileBehavior") {
                Some(Value::Object(settings)) => {
                    settings.shift_remove(PROXY_KEY).is_some() && settings.is_empty()
                }
                settings => settings.is_some(),
            };
            if is_empty {
                map.shift_remove("protocolProfileBehavior");
            }
            // `"basic": null` next to the type in use.
            if let Some(Value::Object(auth)) = map.get_mut("auth") {
                auth.retain(|_, params| !params.is_null());
            }
            map.values_mut().for_each(drop_invalid);
        }
        _ => {}
    }
}

/// The schema requires every header to have a value.
fn fill_headers(value: &mut Value) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(fill_headers),
        Value::Object(map) => {
            if let Some(Value::Array(headers)) = map.get_mut("header") {
                for header in headers.iter_mut().filter_map(Value::as_object_mut) {
                    if let Some(value @ Value::Null) = header.get_mut("value") {
                        *value = "".into();
                    }
                }
            }
            map.values_mut().for_each(fill_headers);
        }
        _ => {}
    }
}

/// The schema rejects `"type": "secret"` on collection variables; newer Postman writes `secret: true`.
fn mark_secrets(collection: &mut Value) {
    let variables = collection.get_mut("variable").and_then(Value::as_array_mut);
    for variable in variables.into_iter().flatten() {
        let Some(map) = variable.as_object_mut() else {
            continue;
        };
        if map.get("type").is_some_and(|kind| kind == "secret") {
            map.shift_remove("type");
            map.insert("secret".into(), true.into());
        }
    }
}

//! The workspace never writes secret values to files. An export with secrets is the user's choice, so the
//! values are filled back in here.

use std::collections::HashMap;

use s1post_store::{Doc, GLOBALS, VariableDoc};
use serde_json::{Map, Value};

use crate::{
    write::{Export, OutFile},
    yaml,
};

/// Places that have variables, by item ID.
fn scopes(export: &Export) -> impl Iterator<Item = (&str, &[VariableDoc])> {
    let collections = export
        .collections
        .iter()
        .filter_map(|tree| match tree.doc.as_ref() {
            Doc::Collection(doc) => Some((tree.id.as_str(), &doc.variables[..])),
            _ => None,
        });
    let environments = export
        .environments
        .iter()
        .map(|one| (one.id.as_str(), &one.doc.variables[..]));
    let globals = export
        .globals
        .iter()
        .map(|doc| (GLOBALS, &doc.variables[..]));
    collections.chain(environments).chain(globals)
}

pub(super) fn put_back(files: &mut [OutFile], export: &Export) -> Result<(), String> {
    let known: HashMap<&str, Vec<(&str, &Value)>> = scopes(export)
        .filter_map(|(id, variables)| {
            let secrets: Vec<(&str, &Value)> = variables
                .iter()
                .filter(|variable| variable.secret)
                .filter_map(|variable| Some((variable.name.as_str(), variable.value.as_ref()?)))
                .collect();
            (!secrets.is_empty()).then_some((id, secrets))
        })
        .collect();
    if known.is_empty() {
        return Ok(());
    }
    for file in files {
        let mut content: Map<String, Value> =
            yaml::parse(&file.bytes).map_err(|error| error.message)?;
        let id = content.get("id").and_then(Value::as_str);
        let Some(secrets) = id.and_then(|id| known.get(id)) else {
            continue;
        };
        let variables = content.get_mut("variables").and_then(Value::as_array_mut);
        for variable in variables.into_iter().flatten() {
            let name = variable.get("name").and_then(Value::as_str);
            let is_secret = variable.get("secret") == Some(&Value::Bool(true));
            let found = secrets.iter().find(|(known, _)| Some(*known) == name);
            if let (true, Some((_, value)), Some(map)) =
                (is_secret, found, variable.as_object_mut())
            {
                map.insert("value".into(), (*value).clone());
            }
        }
        let text = serde_saphyr::to_string(&content).map_err(|error| error.to_string())?;
        file.bytes = text.into_bytes();
    }
    Ok(())
}

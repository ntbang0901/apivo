//! Variables that only apply within a folder or a request. s1post has no variable table at those levels, so
//! a pre-request script sets them.

use std::{
    collections::{BTreeSet, HashSet},
    sync::Arc,
};

use s1post_store::{Doc, Tree, VariableDoc};
use serde_json::Value;

use super::quote;
use crate::Bundle;

/// The statement that sets a variable for this send only.
pub(crate) fn set_before_send(name: &str, value: &Value) -> String {
    let written = match value {
        Value::String(text) if text.contains("{{") => {
            format!("pm.variables.replaceIn({})", quote(text))
        }
        Value::String(text) => quote(text),
        other => other.to_string(),
    };
    format!("pm.variables.set({}, {written});", quote(name))
}

/// Put `lines` at the top of `script`.
pub(crate) fn prepend(mut lines: Vec<String>, script: &mut String) {
    if lines.is_empty() {
        return;
    }
    if !script.is_empty() {
        lines.push(std::mem::take(script));
    }
    *script = lines.join("\n");
}

/// A variable set by a script lasts for the whole collection run, so the collection script removes `names`
/// before every request, or a value of this folder would leak into requests of another folder.
pub(crate) fn clear_between_requests(tree: &mut Tree, names: &BTreeSet<String>) {
    if names.is_empty() {
        return;
    }
    let names: Vec<String> = names.iter().map(|name| quote(name)).collect();
    if let Doc::Collection(doc) = Arc::make_mut(&mut tree.doc) {
        let lines = vec![
            "// Variables of one folder or request must not leak into the requests that run later."
                .to_owned(),
            format!(
                "for (const name of [{}]) pm.variables.unset(name);",
                names.join(", ")
            ),
        ];
        prepend(lines, &mut doc.scripts.before_request);
    }
}

/// A name nobody uses yet becomes a collection variable. A name already used, in the collection or in an environment in
/// `elsewhere`, is set by the folder script, so requests in the folder still get the folder's value. Those names are
/// added to `overridden`.
pub(crate) fn folder_variables(
    own: Vec<VariableDoc>,
    collection: &mut Vec<VariableDoc>,
    elsewhere: &HashSet<String>,
    overridden: &mut BTreeSet<String>,
    script: &mut String,
    at: &str,
    bundle: &mut Bundle,
) {
    let mut lines = vec![];
    for variable in own {
        let name = variable.name.clone();
        let known = collection.iter().find(|one| one.name == name);
        let is_same = known.is_some_and(|known| known.value == variable.value);
        let is_elsewhere = elsewhere.contains(&name);
        if known.is_none() && !is_elsewhere {
            collection.push(variable);
            bundle.note(
                at,
                format!("folder variable {name} was moved up to the collection"),
            );
        } else if variable.enabled && (is_elsewhere || !is_same) {
            lines.push(set_before_send(
                &name,
                variable.value.as_ref().unwrap_or(&Value::Null),
            ));
            bundle.note(
                at,
                format!(
                    "folder variable {name} has the same name as another variable, so it is set in the folder's \
                    pre-request script",
                ),
            );
            overridden.insert(name);
        }
    }
    prepend(lines, script);
}

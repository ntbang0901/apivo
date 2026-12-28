use s1post_store::{EnvironmentDoc, VariableDoc};
use serde_json::Value;

use super::system;
use crate::{
    Bundle,
    foreign::{self, field_of, list_of},
};

pub(super) fn read(value: &Value, bundle: &mut Bundle) {
    let mut name = field_of(value, "environmentName");
    if name.is_empty() {
        name = field_of(value, "name");
    }
    let rows = match value.get("data") {
        Some(_) => list_of(value, "data"),
        None => list_of(value, "variables"),
    };
    let mut encrypted = vec![];
    let variables: Vec<VariableDoc> = rows
        .iter()
        .filter_map(|row| {
            let name = field_of(row, "name");
            let mut text = field_of(row, "value");
            let is_encrypted = row["encrypted"] == Value::Bool(true);
            if is_encrypted {
                // Values encrypted with Thunder Client's key cannot be read back.
                text.clear();
                encrypted.push(name.clone());
            }
            let mut doc = foreign::variable(&name, system::variables_in(&text));
            doc.secret |= is_encrypted;
            (!name.is_empty()).then_some(doc)
        })
        .collect();
    if !encrypted.is_empty() {
        bundle.note(
            &name,
            format!(
                "variable {} is encrypted by Thunder Client and cannot be read; enter its value \
                 again",
                encrypted.join(", ")
            ),
        );
    }
    let linked = field_of(value, "envFile");
    if !linked.is_empty() {
        bundle.note(
            &name,
            format!(
                "this environment also takes variables from file {linked}; import that file too"
            ),
        );
    }
    let is_global = value["global"] == Value::Bool(true) || name == "Global Env";
    if is_global {
        bundle.globals.extend(variables);
    } else {
        bundle.environments.push(EnvironmentDoc {
            name,
            variables,
            ..EnvironmentDoc::default()
        });
    }
}

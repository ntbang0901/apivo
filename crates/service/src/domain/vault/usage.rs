//! Where each vault item is used.

use std::collections::BTreeSet;

use s1post_local::vault_name;
use s1post_store::{Entry, Kind, StoreError};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    route::{Nothing, Route},
};

pub(super) fn routes() -> Vec<Route> {
    vec![Route::new("vault.uses", uses)]
}

#[derive(Clone, Debug, Serialize, TS)]
struct VaultUse {
    /// Vault item name.
    name: String,
    item: String,
    kind: Kind,
    /// Name of the collection, folder, request or environment.
    label: String,
    /// The field holding it, such as `headers`.
    place: String,
}

/// In the open workspace, as saved.
async fn uses(ctx: Ctx, _: Nothing) -> Result<Vec<VaultUse>, ApiError> {
    ctx.files(|files| {
        let mut found = vec![];
        let mut waiting: Vec<String> = files.collections().to_vec();
        waiting.extend(files.environments().iter().cloned());
        waiting.push(s1post_store::GLOBALS.to_owned());
        while let Some(id) = waiting.pop() {
            let Ok(entry) = files.get(&id) else { continue };
            waiting.extend(entry.children.iter().cloned());
            found.extend(in_entry(entry)?);
        }
        Ok::<_, StoreError>(found)
    })
    .await
    .map(sorted)
}

fn sorted(mut uses: Vec<VaultUse>) -> Vec<VaultUse> {
    uses.sort_by(|a, b| (&a.name, &a.label, &a.item).cmp(&(&b.name, &b.label, &b.item)));
    uses
}

fn in_entry(entry: &Entry) -> Result<Vec<VaultUse>, StoreError> {
    let unread = |error: serde_json::Error| StoreError::Refused(error.to_string());
    let Value::Object(mut fields) = serde_json::to_value(entry.doc.as_ref()).map_err(unread)?
    else {
        return Ok(vec![]);
    };
    // Examples are copies of past sends and are not sent.
    fields.remove("examples");
    let mut found = vec![];
    for (place, value) in &fields {
        let mut names = BTreeSet::new();
        collect(value, &mut names);
        let names: BTreeSet<String> = names.iter().map(|name| vault_name(name)).collect();
        found.extend(names.into_iter().map(|name| VaultUse {
            name,
            item: entry.id.clone(),
            kind: entry.kind,
            label: entry.doc.name().to_owned(),
            place: place.clone(),
        }));
    }
    Ok(found)
}

pub(crate) fn collect(value: &Value, names: &mut BTreeSet<String>) {
    match value {
        Value::String(text) => {
            names.extend(references(text));
            names.extend(in_script(text));
        }
        Value::Array(items) => items.iter().for_each(|item| collect(item, names)),
        Value::Object(fields) => fields.values().for_each(|item| collect(item, names)),
        _ => {}
    }
}

/// Names inside `{{vault:name}}`.
fn references(text: &str) -> Vec<String> {
    let mut found = vec![];
    for part in text.split("{{vault:").skip(1) {
        if let Some((name, _)) = part.split_once("}}")
            && !name.contains(['{', '\n'])
        {
            found.push(name.to_owned());
        }
    }
    found
}

/// Literal names in `pm.vault` calls. Names built from variables cannot be known ahead.
pub(super) fn in_script(script: &str) -> Vec<String> {
    asked_names(script).flatten().collect()
}

/// A script calls `pm.vault` with a name only known at run time.
pub(crate) fn builds_names(script: &str) -> bool {
    asked_names(script).any(|name| name.is_none())
}

/// One entry per call, `None` when the name is not a string literal.
fn asked_names(script: &str) -> impl Iterator<Item = Option<String>> {
    script.split(".vault.").skip(1).filter_map(|call| {
        let (method, rest) = call.split_once('(')?;
        matches!(method.trim(), "get" | "set" | "unset").then(|| literal(rest.trim_start()))
    })
}

/// The call's first argument, when it is exactly one string with nothing concatenated.
fn literal(arguments: &str) -> Option<String> {
    let quote = arguments.chars().next().filter(|c| "'\"`".contains(*c))?;
    let (name, after) = arguments[1..].split_once(quote)?;
    let is_whole = after.trim_start().starts_with([',', ')']);
    (is_whole && !name.contains(['\\', '\n', '$'])).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_found_in_text_and_in_scripts() {
        assert_eq!(
            references("Bearer {{vault:Khóa}}{{token}}{{vault:b c}} {{vault:dở"),
            ["Khóa", "b c"]
        );
        let script = r#"
            const a = await pm.vault.get('khóa một');
            pm.vault.set( "hai", a);
            pm.vault.unset(`ba`);
            pm.vault.get(ten); pm.vault.get(`x${1}`); pm.vault.khac('bốn');
        "#;
        assert_eq!(in_script(script), ["khóa một", "hai", "ba"]);
        assert!(builds_names(script));
    }

    #[test]
    fn a_name_put_together_while_running_is_noticed() {
        for script in [
            "pm.vault.get(ten)",
            "pm.vault.get('khóa-' + vùng)",
            "pm.vault.set(`x${1}`, a)",
            "pm.vault.unset( env.name )",
        ] {
            assert!(builds_names(script), "{script}");
            assert!(in_script(script).is_empty(), "{script}");
        }
        for script in [
            "pm.vault.get('a')",
            "pm.vault.set(\"a\", vùng + 1)",
            "pm.vault.get('a' )",
        ] {
            assert!(!builds_names(script), "{script}");
        }
    }
}

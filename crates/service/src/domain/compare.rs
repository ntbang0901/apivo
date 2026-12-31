//! The file changed elsewhere while the user was editing: merge, or show both.

use apivo_runner::Redactor;
use apivo_store::{Doc, SPEC_KEY, StoreError, as_yaml, merge_lines};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Route};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("item.reconcile", reconcile),
        Route::new("item.compare", compare),
    ]
}

#[derive(Deserialize, TS)]
struct Reconcile {
    id: String,
    /// The file as it was when the user started editing.
    base: Doc,
    mine: Doc,
}

#[derive(Serialize, TS)]
struct Reconciled {
    /// All non-conflicting changes merged. Conflicts keep the user's side.
    doc: Doc,
    /// Parts both sides changed differently. Empty means merged with nothing to ask.
    conflicts: Vec<String>,
    /// The version in the file.
    theirs: Doc,
    revision: String,
}

async fn reconcile(ctx: Ctx, params: Reconcile) -> Result<Reconciled, ApiError> {
    let Reconcile { id, base, mine } = params;
    let (theirs, revision) = ctx
        .files(move |files| {
            files.reload()?;
            let entry = files.get(&id)?;
            if let Some(problem) = &entry.problem {
                return Err(StoreError::Broken(problem.message.clone()));
            }
            Ok((entry.doc.as_ref().clone(), entry.revision.clone()))
        })
        .await?;
    let merged = merge_lines(&base, &mine, &theirs)?;
    Ok(Reconciled {
        doc: merged.doc,
        conflicts: merged.conflicts,
        theirs,
        revision,
    })
}

#[derive(Deserialize, TS)]
struct Compare {
    mine: Doc,
    theirs: Doc,
    /// Also shows secrets typed directly into the request.
    reveal: bool,
}

#[derive(Serialize, TS)]
struct Compared {
    /// YAML as in the file.
    mine: String,
    theirs: String,
    /// Some values are masked.
    hidden: bool,
}

/// YAML of the item being compared, and whether any value is masked.
pub(crate) fn shown(doc: &Doc, reveal: bool) -> Result<(String, bool), ApiError> {
    // The record of the specification is the app's own, and noise to a person comparing.
    let mut doc = doc.clone();
    match &mut doc {
        Doc::Request(found) => drop(found.extra.shift_remove(SPEC_KEY)),
        Doc::Collection(found) => drop(found.extra.shift_remove(SPEC_KEY)),
        _ => {}
    }
    let doc = &doc;
    let open = as_yaml(doc)?;
    let covered = as_yaml(&cover(doc)?)?;
    let hidden = open != covered;
    Ok((if reveal { open } else { covered }, hidden))
}

async fn compare(_: Ctx, params: Compare) -> Result<Compared, ApiError> {
    let (mine, first) = shown(&params.mine, params.reveal)?;
    let (theirs, second) = shown(&params.theirs, params.reveal)?;
    Ok(Compared {
        mine,
        theirs,
        hidden: first || second,
    })
}

/// The copy with values that look like typed secrets masked.
pub(crate) fn cover(doc: &Doc) -> Result<Doc, serde_json::Error> {
    let mut value = serde_json::to_value(doc)?;
    cover_value(&mut value);
    serde_json::from_value(value)
}

/// [`cover`] on the content exactly as in the file.
pub(crate) fn cover_value(value: &mut Value) {
    walk(value, "", &Redactor::new());
}

/// `place` is the key holding `value`.
fn walk(value: &mut Value, place: &str, redactor: &Redactor) {
    match value {
        Value::Object(map) if place == "auth" => {
            for (name, value) in map.iter_mut().filter(|(name, _)| *name != "type") {
                hide(value, |text| redactor.named(name, text));
            }
        }
        Value::Object(map) => {
            hide_row(map, place, redactor);
            for (key, value) in map.iter_mut() {
                walk(value, key, redactor);
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|item| walk(item, place, redactor)),
        Value::String(_) if place == "url" => hide(value, |text| redactor.url(text)),
        Value::String(_) if place == "text" => hide(value, |text| redactor.body(text)),
        _ => {}
    }
}

/// A name and value row: header, param, form field, variable.
fn hide_row(row: &mut Map<String, Value>, place: &str, redactor: &Redactor) {
    let Some(name) = row.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return;
    };
    if let Some(value) = row.get_mut("value") {
        hide(value, |text| match place {
            "headers" | "metadata" => redactor.field(&name, text),
            _ => redactor.named(&name, text),
        });
    }
}

/// `{{variable}}` is not a secret, and users need to see it to compare.
fn hide(value: &mut Value, cover: impl Fn(&str) -> String) {
    if let Value::String(text) = value
        && !text.is_empty()
        && !(text.contains("{{") && text.contains("}}"))
    {
        *text = cover(text);
    }
}

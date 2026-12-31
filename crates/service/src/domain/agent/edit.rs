//! Tools that change the workspace. Each asks as the permissions say, journals, then writes.

use std::sync::Arc;

use apivo_agent::patch::{self, Operation};
use apivo_local::ChangeKind;
use apivo_store::{Doc, Kind, Place, SPEC_KEY, StoreError, Tree, Workspace, new_id};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    outward::Outward,
    permit::{AgentChange, AgentWhat},
    run::{Reply, route},
    scripts::{Changed, note_agent_scripts},
    turn::{Step, touch},
    write::{Planned, change_of, permit_change, routes_of, write},
};
use crate::{ApiError, ctx::Ctx};

fn said(error: ApiError) -> String {
    error.message
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Edit {
    changes: Vec<EditOne>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditOne {
    id: String,
    revision: String,
    patch: Vec<Operation>,
}

/// Kinds an agent writes in full. Of the others it changes the name and the description.
const WRITTEN: [Kind; 4] = [
    Kind::Request,
    Kind::Folder,
    Kind::Collection,
    Kind::Environment,
];

fn kind_name(kind: Kind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|name| name.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Why an agent may not make this change, if so.
fn off_limits(kind: Kind, before: &Value, after: &Value) -> Option<String> {
    if before["link"] != after["link"] {
        return Some("agents may not change which request this one follows".into());
    }
    let rest = |doc: &Value| {
        let mut doc = doc.clone();
        if let Some(fields) = doc.as_object_mut() {
            fields.retain(|name, _| name != "name" && name != "description");
        }
        doc
    };
    (!WRITTEN.contains(&kind) && rest(before) != rest(after)).then(|| {
        format!(
            "agents may only change the name and the description of a {}",
            kind_name(kind)
        )
    })
}

/// The record of the specification is hidden from the agent, so a patch may neither drop nor forge
/// it.
fn keep_record(before: &Value, after: &mut Value) {
    if let Some(fields) = after.as_object_mut() {
        match before.get(SPEC_KEY) {
            Some(record) => drop(fields.insert(SPEC_KEY.into(), record.clone())),
            None => drop(fields.remove(SPEC_KEY)),
        }
    }
}

fn planned(files: &Workspace, one: &EditOne) -> Result<Result<Planned, String>, StoreError> {
    let entry = files.get(&one.id)?;
    if let Some(problem) = &entry.problem {
        return Err(StoreError::Broken(problem.message.clone()));
    }
    let name = entry.doc.name();
    if entry.revision != one.revision {
        return Ok(Err(format!(
            "The item changed since you read it: \"{name}\" is now at revision {}. Read it again.",
            entry.revision
        )));
    }
    if patch::writes_cover(&one.patch) {
        return Ok(Err(
            "The patch writes •••, which only stands in for a hidden value. Leave that part alone or use a {{variable}}."
                .into(),
        ));
    }
    let before = serde_json::to_value(entry.doc.as_ref())
        .map_err(|error| StoreError::Refused(error.to_string()))?;
    let mut changed = match patch::apply(&before, &one.patch) {
        Ok(changed) => changed,
        Err(reason) => return Ok(Err(format!("\"{name}\": {reason}"))),
    };
    keep_record(&before, &mut changed);
    let after: Doc = match serde_json::from_value(changed.clone()) {
        Ok(after) => after,
        Err(error) => return Ok(Err(format!("\"{name}\" would not be valid: {error}"))),
    };
    if after.kind() != entry.doc.kind() {
        return Ok(Err(format!(
            "\"{name}\": the kind of an item cannot change"
        )));
    }
    if let Some(reason) = off_limits(after.kind(), &before, &changed) {
        return Ok(Err(format!("\"{name}\": {reason}")));
    }
    Ok(Ok(Planned {
        id: one.id.clone(),
        before: entry.doc.as_ref().clone(),
        after,
        revision: one.revision.clone(),
    }))
}

pub(super) async fn edit(ctx: &Ctx, edit: Edit) -> Result<Reply, String> {
    if edit.changes.is_empty() {
        return Err("there are no changes".into());
    }
    let plans = ctx
        .files(move |files| {
            let plans = edit.changes.iter().map(|one| planned(files, one));
            plans.collect::<Result<Result<Vec<_>, String>, StoreError>>()
        })
        .await
        .map_err(said)??;
    let revisions = write(ctx, &plans).await?;
    let told: Vec<Value> = plans
        .iter()
        .zip(revisions)
        .map(|(one, revision)| json!({ "id": one.id, "revision": revision }))
        .collect();
    Ok(Reply::Data(json!({ "saved": told })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Create {
    inside: Option<String>,
    items: Vec<Value>,
}

/// An item as the agent wrote it, with what goes inside.
fn tree(mut given: Value) -> Result<Tree, String> {
    if patch::holds_cover(&given) {
        return Err("••• only stands in for a hidden value; use a {{variable}} instead".into());
    }
    let fields = given
        .as_object_mut()
        .ok_or("every item must be an object")?;
    let children = match fields.remove("children") {
        Some(Value::Array(children)) => children,
        Some(_) => return Err("children must be a list".into()),
        None => vec![],
    };
    fields.entry("kind").or_insert_with(|| "request".into());
    fields.remove("id");
    // IDs of examples and links belong to the app.
    fields.remove("link");
    fields.remove(SPEC_KEY);
    let name = fields.get("name").cloned().unwrap_or_default();
    let mut doc: Doc = serde_json::from_value(given)
        .map_err(|error| format!("the item {name} is not valid: {error}"))?;
    if !WRITTEN.contains(&doc.kind()) {
        return Err(format!("agents may not create a {}", kind_name(doc.kind())));
    }
    if let Doc::Request(request) = &mut doc {
        request.renew_examples();
    }
    Ok(Tree {
        id: new_id(),
        doc: Arc::new(doc),
        children: children.into_iter().map(tree).collect::<Result<_, _>>()?,
    })
}

fn every(trees: &[Tree]) -> Vec<(String, Arc<Doc>)> {
    let mut found = vec![];
    for tree in trees {
        tree.visit(&mut |one| found.push((one.id.clone(), one.doc.clone())));
    }
    found
}

pub(super) async fn create(ctx: &Ctx, create: Create) -> Result<Reply, String> {
    let trees = create
        .items
        .into_iter()
        .map(tree)
        .collect::<Result<Vec<_>, _>>()?;
    if trees.is_empty() {
        return Err("there are no items".into());
    }
    let outward = Outward::new(ctx).await.map_err(said)?;
    let changes = every(&trees)
        .iter()
        .map(|(_, doc)| change_of(&outward, AgentWhat::Created, None, Some(doc)))
        .collect::<Result<Vec<_>, _>>()?;
    let detours = every(&trees)
        .iter()
        .any(|(_, doc)| routes_of(doc) != Value::Null);
    permit_change(ctx, detours.then(Vec::new), changes).await?;
    let name = trees[0].doc.name().to_owned();
    // The IDs are chosen already, so a create cut short can still be found and taken back, and its
    // scripts are noted before a file holds them.
    let planned: Vec<Value> = every(&trees)
        .iter()
        .map(|(id, doc)| json!({ "id": id, "doc": doc.as_ref() }))
        .collect();
    let roots: Vec<&String> = trees.iter().map(|tree| &tree.id).collect();
    let step = Step::begin(
        ctx,
        "create",
        roots[0],
        &name,
        &json!({ "ids": roots, "docs": planned }),
    )
    .map_err(said)?;
    for (id, doc) in every(&trees) {
        let changed = Changed {
            id: &id,
            old: None,
            new: &doc,
        };
        note_agent_scripts(ctx, &changed).map_err(said)?;
    }
    let inside = create.inside;
    let written = ctx
        .files_as(Some(ChangeKind::Agent), move |files| {
            let place = Place {
                parent: inside,
                index: None,
            };
            let ids = files.insert_all(&trees, &place)?;
            let mut docs = vec![];
            for id in &ids {
                files.tree(id)?.visit(&mut |one| {
                    docs.push(json!({ "id": one.id, "doc": one.doc.as_ref() }));
                });
            }
            Ok((ids, docs))
        })
        .await;
    let (ids, docs) = match written {
        Ok(written) => written,
        Err(error) => {
            step.drop(ctx);
            return Err(error.message);
        }
    };
    let first = ids.first().cloned().unwrap_or_default();
    step.done(ctx, &first, &json!({ "ids": ids, "docs": docs }))
        .map_err(said)?;
    let all: Vec<String> = docs
        .iter()
        .filter_map(|entry| entry["id"].as_str().map(str::to_owned))
        .collect();
    touch(ctx, &all).map_err(said)?;
    let told: Vec<Value> = docs
        .iter()
        .map(|entry| json!({ "id": entry["id"], "name": entry["doc"]["name"] }))
        .collect();
    Ok(Reply::Data(json!({ "created": told })))
}

/// What a request placed here takes from above: the collection's variables, the authorization and
/// the way it travels.
fn surroundings(files: &Workspace, id: &str) -> (Option<String>, String) {
    let line = files.lineage(id);
    let auth = line.iter().find_map(|entry| match entry.doc.as_ref() {
        Doc::Collection(doc) => doc.auth.as_ref(),
        Doc::Folder(doc) => doc.auth.as_ref(),
        _ => None,
    });
    let collection = line.last().map(|entry| entry.id.clone());
    let docs = line.iter().map(|entry| entry.doc.as_ref());
    let routes: Vec<Value> = docs.map(routes_of).collect();
    (collection, format!("{auth:?} {routes:?}"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Relocate {
    ids: Vec<String>,
    inside: String,
    before: Option<String>,
}

pub(super) async fn relocate(ctx: &Ctx, given: Relocate) -> Result<Reply, String> {
    let ids = given.ids.clone();
    let inside = given.inside.clone();
    let before = given.before.clone();
    let (docs, target, index, sensitive) = ctx
        .files(move |files| {
            let docs = ids.iter().map(|id| Ok(files.get(id)?.doc.clone()));
            let docs = docs.collect::<Result<Vec<_>, StoreError>>()?;
            let target = files.get(&inside)?.clone();
            let index =
                before.and_then(|one| target.children.iter().position(|child| *child == one));
            let into = surroundings(files, &inside);
            let sensitive = ids.iter().any(|id| {
                let parent = files.get(id).ok().and_then(|entry| entry.parent.clone());
                parent.is_some_and(|parent| surroundings(files, &parent) != into)
            });
            Ok((docs, target.doc.name().to_owned(), index, sensitive))
        })
        .await
        .map_err(said)?;
    let changes = docs
        .iter()
        .map(|doc| AgentChange {
            name: doc.name().to_owned(),
            kind: Some(doc.kind()),
            what: AgentWhat::Moved,
            before: String::new(),
            after: target.clone(),
        })
        .collect();
    permit_change(ctx, sensitive.then(Vec::new), changes).await?;
    let mut steps = vec![];
    for (id, doc) in given.ids.iter().zip(&docs) {
        let step = Step::begin(ctx, "move", id, doc.name(), &json!({}));
        steps.push(step.map_err(said)?);
    }
    let params = json!({
        "ids": given.ids,
        "place": { "parent": given.inside, "index": index },
    });
    let moved = match route(ctx, "item.move", params).await {
        Ok(moved) => moved,
        Err(error) => {
            steps.into_iter().for_each(|step| step.drop(ctx));
            return Err(error);
        }
    };
    for (step, id) in steps.into_iter().zip(&given.ids) {
        let places: Vec<&Value> = moved["undo"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|place| place["id"] == **id)
            .collect();
        let detail = json!({ "places": places, "parent": given.inside });
        step.done(ctx, id, &detail).map_err(said)?;
    }
    Ok(Reply::Data(json!({ "moved": given.ids })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Delete {
    ids: Vec<String>,
}

pub(super) fn whole(tree: &Tree) -> Value {
    json!({
        "id": tree.id,
        "doc": tree.doc.as_ref(),
        "children": tree.children.iter().map(whole).collect::<Vec<_>>(),
    })
}

pub(super) async fn delete(ctx: &Ctx, given: Delete) -> Result<Reply, String> {
    let ids = given.ids.clone();
    let items = ctx
        .files(move |files| {
            ids.iter()
                .map(|id| {
                    let parent = files.get(id)?.parent.clone();
                    Ok((files.tree(id)?, parent))
                })
                .collect::<Result<Vec<_>, StoreError>>()
        })
        .await
        .map_err(said)?;
    let outward = Outward::new(ctx).await.map_err(said)?;
    let changes = items
        .iter()
        .map(|(tree, _)| change_of(&outward, AgentWhat::Deleted, Some(&tree.doc), None))
        .collect::<Result<Vec<_>, _>>()?;
    permit_change(ctx, None, changes).await?;
    for (tree, parent) in &items {
        let detail = json!({ "tree": whole(tree), "parent": parent });
        let step = Step::begin(ctx, "delete", &tree.id, tree.doc.name(), &detail).map_err(said)?;
        match route(ctx, "item.remove", json!({ "ids": [tree.id] })).await {
            Ok(removed) => {
                let mut detail = detail.clone();
                detail["trash"] = removed["trash"][0].clone();
                step.done(ctx, &tree.id, &detail).map_err(said)?;
            }
            Err(error) => {
                step.drop(ctx);
                return Err(error);
            }
        }
    }
    Ok(Reply::Data(json!({ "inTrash": given.ids })))
}

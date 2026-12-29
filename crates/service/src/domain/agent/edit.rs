//! Tools that change the workspace. Each asks as the permissions say, journals, then writes.

use std::sync::Arc;

use apivo_agent::{
    patch::{self, Operation},
    policy::Deed,
};
use apivo_local::ChangeKind;
use apivo_store::{Doc, Place, Save, StoreError, Tree, Workspace, new_id};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    outward::Outward,
    permit::{AgentAction, AgentChange, AgentWhat, permit},
    reach::{address_variables, note_agent_scripts},
    run::{Reply, route},
    turn::{Step, touch},
};
use crate::{ApiError, ctx::Ctx};

/// Parts of an item that decide where requests go and who they sign in as.
const SENSITIVE: [&str; 5] = [
    "/url",
    "/auth",
    "/settings/proxy",
    "/settings/verifyTls",
    "/settings/keepAuthorization",
];

fn said(error: ApiError) -> String {
    error.message
}

/// Item content as the user reads it in a question, typed secrets covered.
fn shown(outward: &Outward, doc: Option<&Doc>) -> Result<String, String> {
    let Some(doc) = doc else {
        return Ok(String::new());
    };
    let (yaml, _) = crate::domain::compare::shown(doc, false).map_err(said)?;
    Ok(outward.text(&yaml))
}

fn change_of(
    outward: &Outward,
    what: AgentWhat,
    before: Option<&Doc>,
    after: Option<&Doc>,
) -> Result<AgentChange, String> {
    let doc = after.or(before);
    Ok(AgentChange {
        name: doc.map(|doc| doc.name().to_owned()).unwrap_or_default(),
        kind: doc.map(Doc::kind),
        what,
        before: shown(outward, before)?,
        after: shown(outward, after)?,
    })
}

fn is_sensitive(before: &Value, after: &Value) -> bool {
    SENSITIVE
        .iter()
        .any(|place| before.pointer(place) != after.pointer(place))
}

/// Names whose rows differ between the two versions.
fn changed_variables(before: &Doc, after: &Doc) -> Result<Vec<String>, String> {
    let rows = |doc: &Doc| -> Result<Vec<Value>, String> {
        let value = serde_json::to_value(doc).map_err(|error| error.to_string())?;
        Ok(value["variables"].as_array().cloned().unwrap_or_default())
    };
    let (before, after) = (rows(before)?, rows(after)?);
    let differs = |from: &[Value], other: &[Value]| -> Vec<String> {
        from.iter()
            .filter(|row| !other.contains(row))
            .filter_map(|row| row["name"].as_str().map(str::to_owned))
            .collect()
    };
    Ok([differs(&before, &after), differs(&after, &before)].concat())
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

struct Planned {
    id: String,
    before: Doc,
    after: Doc,
    revision: String,
    sensitive: bool,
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
    let changed = match patch::apply(&before, &one.patch) {
        Ok(changed) => changed,
        Err(reason) => return Ok(Err(format!("\"{name}\": {reason}"))),
    };
    let after: Doc = match serde_json::from_value(changed.clone()) {
        Ok(after) => after,
        Err(error) => return Ok(Err(format!("\"{name}\" would not be valid: {error}"))),
    };
    if after.kind() != entry.doc.kind() {
        return Ok(Err(format!(
            "\"{name}\": the kind of an item cannot change"
        )));
    }
    Ok(Ok(Planned {
        id: one.id.clone(),
        sensitive: is_sensitive(&before, &changed),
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
    let addresses = ctx
        .files(|files| address_variables(files))
        .await
        .map_err(said)?;
    let mut plans = plans;
    for one in &mut plans {
        one.sensitive |= changed_variables(&one.before, &one.after)?
            .iter()
            .any(|name| addresses.contains(name));
    }
    let outward = Outward::new(ctx).await.map_err(said)?;
    let changes = plans
        .iter()
        .map(|one| {
            change_of(
                &outward,
                AgentWhat::Changed,
                Some(&one.before),
                Some(&one.after),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    match plans.iter().any(|one| one.sensitive) {
        true => {
            permit(ctx, Deed::Sensitive, "sensitive", || {
                AgentAction::Sensitive { changes }
            })
            .await?
        }
        false => {
            permit(ctx, Deed::Change, "change", || AgentAction::Change {
                changes,
            })
            .await?
        }
    }
    let revisions = save(ctx, &plans).await?;
    let told: Vec<Value> = plans
        .iter()
        .zip(revisions)
        .map(|(one, revision)| json!({ "id": one.id, "revision": revision }))
        .collect();
    Ok(Reply::Data(json!({ "saved": told })))
}

/// Writes all changes or none, each journalled.
async fn save(ctx: &Ctx, plans: &[Planned]) -> Result<Vec<String>, String> {
    let mut steps = vec![];
    for one in plans {
        let detail = json!({ "before": one.before, "after": one.after });
        let step = Step::begin(ctx, "edit", &one.id, one.after.name(), &detail);
        steps.push(step.map_err(said)?);
    }
    let saves: Vec<Save> = plans
        .iter()
        .map(|one| Save {
            id: one.id.clone(),
            doc: one.after.clone(),
            expected: Some(one.revision.clone()),
        })
        .collect();
    let ids: Vec<String> = plans.iter().map(|one| one.id.clone()).collect();
    let written = ctx
        .files_as(Some(ChangeKind::Agent), move |files| {
            files.reload()?;
            let revisions = files.save_all(saves)?;
            let docs = ids.iter().map(|id| Ok(files.get(id)?.doc.clone()));
            let docs = docs.collect::<Result<Vec<_>, StoreError>>()?;
            Ok((revisions, docs))
        })
        .await;
    let (revisions, docs) = match written {
        Ok(written) => written,
        Err(error) => {
            steps.into_iter().for_each(|step| step.drop(ctx));
            return Err(error.message);
        }
    };
    for ((step, one), doc) in steps.into_iter().zip(plans).zip(&docs) {
        note_agent_scripts(ctx, &one.id, Some(&one.before), doc).map_err(said)?;
        let detail = json!({ "before": one.before, "after": doc.as_ref() });
        step.done(ctx, &one.id, &detail).map_err(said)?;
    }
    Ok(revisions)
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
    let name = fields.get("name").cloned().unwrap_or_default();
    let mut doc: Doc = serde_json::from_value(given)
        .map_err(|error| format!("the item {name} is not valid: {error}"))?;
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
    permit(ctx, Deed::Change, "change", || AgentAction::Change {
        changes,
    })
    .await?;
    let name = trees[0].doc.name().to_owned();
    let step = Step::begin(ctx, "create", "", &name, &json!({})).map_err(said)?;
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
    for entry in &docs {
        let id = entry["id"].as_str().unwrap_or_default();
        let doc: Doc = serde_json::from_value(entry["doc"].clone()).map_err(|e| e.to_string())?;
        note_agent_scripts(ctx, id, None, &doc).map_err(said)?;
    }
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

/// What a request placed here takes from above: the collection's variables and the authorization.
fn surroundings(files: &Workspace, id: &str) -> (Option<String>, String) {
    let line = files.lineage(id);
    let auth = line.iter().find_map(|entry| match entry.doc.as_ref() {
        Doc::Collection(doc) => doc.auth.as_ref(),
        Doc::Folder(doc) => doc.auth.as_ref(),
        _ => None,
    });
    let collection = line.last().map(|entry| entry.id.clone());
    (collection, format!("{auth:?}"))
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
    match sensitive {
        true => {
            permit(ctx, Deed::Sensitive, "sensitive", || {
                AgentAction::Sensitive { changes }
            })
            .await?;
        }
        false => {
            permit(ctx, Deed::Change, "change", || AgentAction::Change {
                changes,
            })
            .await?;
        }
    }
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

fn whole(tree: &Tree) -> Value {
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
    permit(ctx, Deed::Change, "change", || AgentAction::Change {
        changes,
    })
    .await?;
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

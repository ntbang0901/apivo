//! Taking back what an agent created, deleted or moved.

use std::sync::Arc;

use apivo_local::{AgentStep, ChangeKind};
use apivo_store::{Doc, Place, Placed, StoreError, Tree};
use serde_json::{Value, json};

use super::{UndoReport, ask, detail, doc, done, keep, said};
use crate::{
    ctx::Ctx,
    domain::agent::{
        edit::whole,
        run::route,
        turn::{Step, touch},
    },
};

/// The folder an item is in now, `None` when the item is gone.
async fn parent_of(ctx: &Ctx, id: &str) -> Result<Option<Option<String>>, String> {
    let id = id.to_owned();
    ctx.files(move |files| Ok(files.get(&id).ok().map(|entry| entry.parent.clone())))
        .await
        .map_err(said)
}

pub(super) async fn undo_create(
    ctx: &Ctx,
    step: &AgentStep,
    report: &mut UndoReport,
    over: bool,
) -> Result<(), String> {
    let detail = detail(step);
    let created: Vec<(String, Option<Doc>)> = detail["docs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|one| {
            let id = one["id"].as_str().unwrap_or_default().to_owned();
            (id, doc(&one["doc"]))
        })
        .collect();
    let roots: Vec<String> = detail["ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str().map(str::to_owned))
        .collect();
    let (known, tops) = (created, roots.clone());
    let (present, touched) = ctx
        .files(move |files| {
            let mut present = vec![];
            let mut touched = false;
            for id in &tops {
                let Ok(tree) = files.tree(id) else { continue };
                present.push((id.clone(), tree.clone()));
                tree.visit(&mut |one| {
                    let was = known.iter().find(|(known, _)| *known == one.id);
                    // Added or edited by someone else since.
                    touched |= was.is_none_or(|(_, doc)| doc.as_ref() != Some(one.doc.as_ref()));
                });
            }
            Ok((present, touched))
        })
        .await
        .map_err(said)?;
    if touched && !over {
        return ask(ctx, step, report, vec![]);
    }
    for (id, tree) in present {
        remove(ctx, &tree, None).await?;
        touch(ctx, &[id]).map_err(said)?;
    }
    done(ctx, step, report)
}

/// Moves to the trash and journals it, so the undo can itself be undone.
async fn remove(ctx: &Ctx, tree: &Tree, parent: Option<&str>) -> Result<(), String> {
    let id = tree.id.clone();
    let parent = match parent {
        Some(parent) => Some(parent.to_owned()),
        None => ctx
            .files(move |files| Ok(files.get(&id)?.parent.clone()))
            .await
            .map_err(said)?,
    };
    let mut detail = json!({ "tree": whole(tree), "parent": parent });
    let step = Step::begin(ctx, "delete", &tree.id, tree.doc.name(), &detail).map_err(said)?;
    let removed = match route(ctx, "item.remove", json!({ "ids": [tree.id] })).await {
        Ok(removed) => removed,
        Err(error) => {
            step.drop(ctx);
            return Err(error);
        }
    };
    detail["trash"] = removed["trash"][0].clone();
    step.done(ctx, &tree.id, &detail).map_err(said)
}

fn rebuild(value: &Value) -> Option<Tree> {
    Some(Tree {
        id: value["id"].as_str()?.to_owned(),
        doc: Arc::new(doc(&value["doc"])?),
        children: value["children"]
            .as_array()?
            .iter()
            .map(rebuild)
            .collect::<Option<_>>()?,
    })
}

pub(super) async fn undo_delete(
    ctx: &Ctx,
    step: &AgentStep,
    report: &mut UndoReport,
) -> Result<(), String> {
    let detail = detail(step);
    let id = step.item.clone();
    let wanted = id.clone();
    let is_there = ctx
        .files(move |files| Ok(files.get(&wanted).is_ok()))
        .await
        .map_err(said)?;
    if is_there {
        return done(ctx, step, report);
    }
    let restored = match detail["trash"].as_str() {
        Some(trash) => route(ctx, "trash.restore", json!({ "id": trash }))
            .await
            .is_ok(),
        None => false,
    };
    if !restored {
        // The trash was emptied; the journal still holds the content.
        let Some(tree) = rebuild(&detail["tree"]) else {
            return keep(ctx, step, report);
        };
        let parent = detail["parent"].as_str().map(str::to_owned);
        let put = ctx
            .files_as(Some(ChangeKind::Agent), move |files| {
                let parent = parent.filter(|id| files.get(id).is_ok());
                let place = Place {
                    parent,
                    index: None,
                };
                files.insert(&tree, &place)
            })
            .await;
        if put.is_err() {
            return keep(ctx, step, report);
        }
    }
    let wanted = id.clone();
    let docs = ctx
        .files(move |files| {
            let mut docs = vec![];
            files.tree(&wanted)?.visit(&mut |one| {
                docs.push(json!({ "id": one.id, "doc": one.doc.as_ref() }));
            });
            Ok(docs)
        })
        .await
        .map_err(said)?;
    let redo = json!({ "ids": [id], "docs": docs });
    let line = Step::begin(ctx, "create", &id, &step.name, &redo).map_err(said)?;
    line.done(ctx, &id, &redo).map_err(said)?;
    done(ctx, step, report)
}

pub(super) async fn undo_move(
    ctx: &Ctx,
    step: &AgentStep,
    report: &mut UndoReport,
    over: bool,
) -> Result<(), String> {
    let detail = detail(step);
    let places: Vec<Placed> = serde_json::from_value(detail["places"].clone()).unwrap_or_default();
    if places.is_empty() {
        return redo_move(ctx, step, report, over).await;
    }
    let id = step.item.clone();
    let expected = detail["parent"].as_str().map(str::to_owned);
    let from = detail["places"][0]["parent"].as_str().map(str::to_owned);
    let Some(parent) = parent_of(ctx, &id).await? else {
        return keep(ctx, step, report);
    };
    if from != expected && parent == from {
        return done(ctx, step, report);
    }
    // The folder it came from may be gone as well.
    if let Some(from) = &from
        && parent_of(ctx, from).await?.is_none()
    {
        return keep(ctx, step, report);
    }
    if parent != expected && !over {
        return ask(ctx, step, report, vec![]);
    }
    let wanted = id.clone();
    let moved = ctx
        .files_as(Some(ChangeKind::Agent), move |files| {
            let entry = files.get(&wanted)?;
            let siblings = match &entry.parent {
                Some(parent) => files.get(parent)?.children.clone(),
                None => vec![],
            };
            let index = siblings.iter().position(|one| *one == wanted);
            let parent = entry.parent.clone();
            files.put_back(&places)?;
            Ok::<_, StoreError>((parent, index))
        })
        .await
        .map_err(said)?;
    let (parent, index) = moved;
    let now = parent_of(ctx, &id).await?.flatten();
    // Undoing the undo puts it where the agent had put it.
    let redo = json!({ "places": [], "parent": now, "from": parent, "index": index });
    let line = Step::begin(ctx, "move", &id, &step.name, &redo).map_err(said)?;
    line.done(ctx, &id, &redo).map_err(said)?;
    done(ctx, step, report)
}

/// Undoing the undo of a move takes it back to where the agent had put it.
async fn redo_move(
    ctx: &Ctx,
    step: &AgentStep,
    report: &mut UndoReport,
    over: bool,
) -> Result<(), String> {
    let detail = detail(step);
    let id = step.item.clone();
    let expected = detail["parent"].as_str().map(str::to_owned);
    let (Some(parent), Some(from)) = (parent_of(ctx, &id).await?, detail["from"].as_str()) else {
        return keep(ctx, step, report);
    };
    if parent_of(ctx, from).await?.is_none() {
        return keep(ctx, step, report);
    }
    if parent != expected && !over {
        return ask(ctx, step, report, vec![]);
    }
    let params = json!({ "ids": [id], "place": { "parent": from, "index": detail["index"] } });
    let moved = route(ctx, "item.move", params).await?;
    let redo = json!({ "places": moved["undo"], "parent": from });
    let line = Step::begin(ctx, "move", &id, &step.name, &redo).map_err(said)?;
    line.done(ctx, &id, &redo).map_err(said)?;
    done(ctx, step, report)
}

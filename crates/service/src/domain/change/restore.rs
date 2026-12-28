//! Restores an item, or a whole collection, to a point in history. That is itself an edit, so it
//! can be undone the same way.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use s1post_local::ChangeKind;
use s1post_store::{Doc, Kind, PartChange, Place, StoreError, Tree, Workspace, diff};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::sources::{History, Node, Point};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{git::method_of, trash},
    route::Route,
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("change.restore", restore),
        Route::new("change.preview", preview),
        Route::new("change.restoreTree", restore_tree),
    ]
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct RestoreVersion {
    item: String,
    reference: String,
    /// Restore only these parts, such as `body`. Empty means the whole item.
    parts: Option<Vec<String>>,
}

/// The current version with the chosen parts taken from the old one.
fn mix(current: &Doc, old: &Doc, parts: &[String]) -> Result<Doc, ApiError> {
    let (mut doc, old) = (serde_json::to_value(current)?, serde_json::to_value(old)?);
    if let (Some(doc), Some(old)) = (doc.as_object_mut(), old.as_object()) {
        for part in parts.iter().filter(|part| *part != "kind") {
            match old.get(part) {
                Some(value) => drop(doc.insert(part.clone(), value.clone())),
                None => drop(doc.remove(part)),
            }
        }
    }
    Ok(serde_json::from_value(doc)?)
}

/// Puts a missing item back into what contained it.
fn bring_back(
    files: &mut Workspace,
    id: &str,
    doc: &Doc,
    parent: Option<&str>,
) -> Result<(), StoreError> {
    let place = Place {
        parent: parent.map(str::to_owned),
        index: None,
    };
    let tree = Tree {
        id: id.to_owned(),
        doc: Arc::new(doc.clone()),
        children: vec![],
    };
    files.insert(&tree, &place)?;
    // Adding rederives a linked copy's own parts; overwrite to match the old version.
    files.rewrite(id, doc)
}

async fn restore(ctx: Ctx, params: RestoreVersion) -> Result<(), ApiError> {
    let id = params.item.clone();
    let (doc, parent, exists) = ctx
        .blocking(move |ctx| {
            let history = History::read(ctx)?;
            let version = history.version(&params.item, &Point::parse(&params.reference)?)?;
            let old = version.kept().ok_or_else(|| {
                ApiError::refused("this version cannot be read, so it cannot be restored")
            })?;
            let current = history.current(&params.item);
            let doc = match (&params.parts, &current) {
                (Some(parts), Some(current)) => mix(current, &old.doc, parts)?,
                (Some(_), None) => {
                    return Err(ApiError::refused(
                        "this item was deleted; only the whole item can be restored",
                    ));
                }
                (None, _) => old.doc.clone(),
            };
            let parent = version.parent.clone();
            let lost_home = current.is_none()
                && parent
                    .as_ref()
                    .is_some_and(|parent| !history.now.contains_key(parent));
            if lost_home {
                return Err(ApiError::refused(
                    "what contained this item is gone. Restore that collection or folder first",
                ));
            }
            Ok((doc, parent, current.is_some()))
        })
        .await?;
    ctx.files_as(Some(ChangeKind::Restored), move |files| {
        files.reload()?;
        match exists {
            true => files.rewrite(&id, &doc),
            false => bring_back(files, &id, &doc, parent.as_deref()),
        }
    })
    .await
}

#[derive(Clone, Deserialize, TS)]
struct CollectionPoint {
    /// Collection or folder.
    id: String,
    reference: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum TreeStepKind {
    BringBack,
    Revert,
    Remove,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct TreeStep {
    item: String,
    name: String,
    kind: Kind,
    method: Option<String>,
    step: TreeStepKind,
    /// Parts that will change in what is restored.
    parts: Vec<PartChange>,
}

struct Todo {
    step: TreeStepKind,
    id: String,
    name: String,
    kind: Kind,
    method: Option<String>,
    then: Option<Node>,
    parts: Vec<PartChange>,
    /// Levels below the chosen item, to rebuild containers first.
    depth: usize,
}

/// Levels from `id` up to `root`, `None` when not inside it.
fn depth<'a>(id: &'a str, root: &str, parent: impl Fn(&str) -> Option<&'a str>) -> Option<usize> {
    let mut at = id;
    let mut seen = HashSet::new();
    let mut depth = 0;
    while at != root {
        if !seen.insert(at) {
            return None;
        }
        at = parent(at)?;
        depth += 1;
    }
    Some(depth)
}

fn plan(
    history: &History,
    root: &str,
    then: &HashMap<String, Node>,
) -> Result<Vec<Todo>, ApiError> {
    if !then.contains_key(root) {
        return Err(ApiError::refused(
            "this collection or folder did not exist at that time",
        ));
    }
    let parent_then = |id: &str| then.get(id)?.parent.as_deref();
    let parent_now = |id: &str| history.now.get(id)?.parent.as_deref();
    let mut todo = vec![];
    for (id, node) in then {
        let Some(depth) = depth(id, root, parent_then) else {
            continue;
        };
        let (step, parts) = match history.now.get(id) {
            None => (TreeStepKind::BringBack, vec![]),
            Some(now) => {
                let parts = diff(&now.written, &node.parsed.doc);
                // The chosen item stays where it is; only its content returns.
                let moved = id != root && now.parent != node.parent;
                if parts.is_empty() && !moved {
                    continue;
                }
                (TreeStepKind::Revert, parts)
            }
        };
        todo.push(Todo {
            step,
            id: id.clone(),
            name: node.parsed.doc.name().to_owned(),
            kind: node.kind,
            method: method_of(&node.parsed.doc),
            then: Some(node.clone()),
            parts,
            depth,
        });
    }
    for (id, now) in &history.now {
        let Some(depth) = depth(id, root, parent_now) else {
            continue;
        };
        if !then.contains_key(id) {
            todo.push(Todo {
                step: TreeStepKind::Remove,
                id: id.clone(),
                name: now.name.clone(),
                kind: now.kind,
                method: method_of(&now.written),
                then: None,
                parts: vec![],
                depth,
            });
        } else if self::depth(id, root, parent_then).is_none() {
            // It was outside then: move it back instead of deleting.
            let node = then[id].clone();
            todo.push(Todo {
                step: TreeStepKind::Revert,
                id: id.clone(),
                name: now.name.clone(),
                kind: now.kind,
                method: method_of(&node.parsed.doc),
                parts: diff(&now.written, &node.parsed.doc),
                then: Some(node),
                depth,
            });
        }
    }
    todo.sort_by(|a, b| (a.depth, &a.name, &a.id).cmp(&(b.depth, &b.name, &b.id)));
    Ok(todo)
}

fn read_plan(ctx: &Ctx, params: &CollectionPoint) -> Result<Vec<Todo>, ApiError> {
    let history = History::read(ctx)?;
    let then = history.snapshot(&Point::parse(&params.reference)?)?;
    plan(&history, &params.id, &then)
}

/// Previews what would change without touching any file.
async fn preview(ctx: Ctx, params: CollectionPoint) -> Result<Vec<TreeStep>, ApiError> {
    ctx.blocking(move |ctx| {
        let todo = read_plan(ctx, &params)?;
        Ok(todo
            .into_iter()
            .map(|todo| TreeStep {
                item: todo.id,
                name: todo.name,
                kind: todo.kind,
                method: todo.method,
                step: todo.step,
                parts: todo.parts,
            })
            .collect())
    })
    .await
}

#[derive(Serialize, TS)]
struct RestoredCollection {
    changed: u32,
}

async fn restore_tree(ctx: Ctx, params: CollectionPoint) -> Result<RestoredCollection, ApiError> {
    let todo = ctx.blocking(move |ctx| read_plan(ctx, &params)).await?;
    let changed = u32::try_from(todo.len()).unwrap_or(u32::MAX);
    let folder = trash::folder(&ctx)?;
    let caller = ctx.clone();
    let failure = ctx
        .files_as(Some(ChangeKind::Restored), move |files| {
            files.reload()?;
            let mut gone = vec![];
            for todo in &todo {
                let Some(node) = &todo.then else {
                    gone.push(todo.id.clone());
                    continue;
                };
                let parent = node.parent.as_deref();
                if todo.step == TreeStepKind::BringBack {
                    bring_back(files, &todo.id, &node.parsed.doc, parent)?;
                    continue;
                }
                let moved = todo.depth > 0 && files.get(&todo.id)?.parent.as_deref() != parent;
                if moved {
                    let place = Place {
                        parent: node.parent.clone(),
                        index: None,
                    };
                    files.relocate(std::slice::from_ref(&todo.id), &place)?;
                }
                files.rewrite(&todo.id, &node.parsed.doc)?;
            }
            // What appeared after that point goes to the trash and can be recovered.
            let (thrown, failure) = trash::throw(files, &gone, &folder);
            Ok(trash::remember(&caller, &thrown)
                .err()
                .or(failure.map(ApiError::from)))
        })
        .await?;
    match failure {
        Some(error) => Err(error),
        None => Ok(RestoredCollection { changed }),
    }
}

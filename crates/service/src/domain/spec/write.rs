//! Writing what was chosen from a comparison, and taking it back without losing later edits.

use std::{collections::HashSet, sync::Arc};

use apivo_local::ChangeKind;
use apivo_spec::drift::{Added, Comparison};
use apivo_store::{CollectionSpec, Doc, Place, RequestSpec, Save, Tree, Workspace, merge_lines};

use crate::{ApiError, ctx::Ctx, domain::trash};

/// What one apply wrote, enough to take it back.
#[derive(Clone)]
pub(crate) struct Done {
    pub space: String,
    pub collection: String,
    /// The record of the collection, before and after.
    record: (CollectionSpec, CollectionSpec),
    /// ID, before, after.
    pub changed: Vec<(String, Arc<Doc>, Arc<Doc>)>,
    pub added: Vec<(String, Arc<Doc>)>,
    pub folders: Vec<String>,
}

pub(crate) struct Written {
    pub done: Done,
    pub updated: usize,
    pub added: usize,
    /// Names of requests edited since the comparison, which were left as they are.
    pub stale: Vec<String>,
}

fn record_of(
    files: &Workspace,
    collection: &str,
) -> Result<(Doc, Option<CollectionSpec>), ApiError> {
    let doc = files.get(collection)?.doc.as_ref().clone();
    let Doc::Collection(found) = &doc else {
        return Err(ApiError::refused("this is not a collection"));
    };
    let record = CollectionSpec::of(&found.extra);
    Ok((doc, record))
}

/// Replaces the specification record of a collection, leaving the rest as it is on disk now.
pub(crate) fn put_record(
    files: &mut Workspace,
    collection: &str,
    record: Option<&CollectionSpec>,
) -> Result<(), ApiError> {
    let (mut doc, _) = record_of(files, collection)?;
    if let Doc::Collection(found) = &mut doc {
        record.cloned().unwrap_or_default().put(&mut found.extra);
    }
    files.save_all(vec![Save {
        id: collection.to_owned(),
        doc,
        expected: None,
    }])?;
    Ok(())
}

/// The folder of the collection that stands for `wanted` of the specification, made when missing.
fn folder_for(
    files: &mut Workspace,
    collection: &str,
    wanted: &[(String, Arc<Doc>)],
    made: &mut Vec<String>,
) -> Result<String, ApiError> {
    let mut parent = collection.to_owned();
    for (id, doc) in wanted {
        let children = files.get(&parent)?.children.clone();
        let is_folder = |child: &String| {
            files
                .get(child)
                .ok()
                .filter(|entry| matches!(entry.doc.as_ref(), Doc::Folder(_)))
        };
        let same_id = children
            .iter()
            .find(|child| *child == id && is_folder(child).is_some());
        let same_name = children
            .iter()
            .find(|child| is_folder(child).is_some_and(|entry| entry.doc.name() == doc.name()));
        parent = match same_id.or(same_name) {
            Some(found) => found.clone(),
            None => {
                let place = Place {
                    parent: Some(parent),
                    index: None,
                };
                // With the ID from the specification, two machines taking the same update and then
                // syncing end up with one folder.
                let folder = Tree {
                    id: id.clone(),
                    doc: doc.clone(),
                    children: vec![],
                };
                let id = files.insert(&folder, &place)?;
                made.push(id.clone());
                id
            }
        };
    }
    Ok(parent)
}

fn add(
    files: &mut Workspace,
    collection: &str,
    all: &[Added],
    done: &mut Done,
    stale: &mut Vec<String>,
) -> Result<(), ApiError> {
    let mut known = HashSet::new();
    files.tree(collection)?.visit(&mut |one| {
        if let Doc::Request(doc) = one.doc.as_ref() {
            known.extend(RequestSpec::of(&doc.extra).map(|spec| spec.at));
        }
    });
    for one in all {
        // Added since the comparison, by applying it twice or by someone else.
        if let Doc::Request(doc) = one.tree.doc.as_ref()
            && RequestSpec::of(&doc.extra).is_some_and(|spec| known.contains(&spec.at))
        {
            stale.push(doc.name.clone());
            continue;
        }
        let parent = folder_for(files, collection, &one.folders, &mut done.folders)?;
        let place = Place {
            parent: Some(parent),
            index: None,
        };
        // The ID from the specification may be taken, by a request of another collection.
        let tree = match files.get(&one.tree.id) {
            Ok(_) => Tree::leaf(one.tree.doc.as_ref().clone()),
            Err(_) => one.tree.clone(),
        };
        let id = files.insert(&tree, &place)?;
        done.added.push((id.clone(), files.get(&id)?.doc.clone()));
    }
    Ok(())
}

pub(crate) struct Order {
    pub collection: String,
    pub comparison: Comparison,
    /// The version of each request when it was compared.
    pub revisions: std::collections::HashMap<String, String>,
    /// The document that was compared with, as the collection will remember it.
    pub source: String,
    pub applied: i64,
    /// Who the local history says made the change.
    pub kind: ChangeKind,
}

fn write(
    files: &mut Workspace,
    ctx: &Ctx,
    trash: &std::path::Path,
    space: String,
    order: Order,
) -> Result<Written, ApiError> {
    let Order {
        collection,
        comparison,
        revisions,
        source,
        applied,
        kind: _,
    } = order;
    let (mut doc, record) = record_of(files, &collection)?;
    let next = match comparison.settles {
        true => CollectionSpec {
            source,
            applied: Some(applied),
            ..comparison.record
        },
        false => comparison.record,
    };
    let mut done = Done {
        space,
        collection: collection.clone(),
        record: (record.unwrap_or_default(), next.clone()),
        changed: vec![],
        added: vec![],
        folders: vec![],
    };
    let mut stale = vec![];
    let mut saves = vec![];
    for (id, after) in comparison.updates {
        let Ok(entry) = files.get(&id) else {
            stale.push(after.name);
            continue;
        };
        if revisions.get(&id) != Some(&entry.revision) {
            stale.push(entry.doc.name().to_owned());
            continue;
        }
        saves.push(Save {
            id: id.clone(),
            doc: Doc::Request(Box::new(after)),
            expected: Some(entry.revision.clone()),
        });
        done.changed
            .push((id, entry.doc.clone(), entry.doc.clone()));
    }
    if let Doc::Collection(found) = &mut doc {
        next.put(&mut found.extra);
    }
    saves.push(Save {
        id: collection.clone(),
        doc,
        expected: None,
    });
    let updated = saves
        .iter()
        .filter(|save| comparison.updated.contains(&save.id))
        .count();
    files.save_all(saves)?;
    for (id, _, after) in &mut done.changed {
        *after = files.get(id)?.doc.clone();
    }
    // All or nothing: half an update would have no undo.
    if let Err(error) = add(files, &collection, &comparison.adds, &mut done, &mut stale) {
        revert(files, ctx, trash, done)?;
        return Err(ApiError {
            message: format!("{}; nothing was changed", error.message),
            ..error
        });
    }
    let added = done.added.len();
    Ok(Written {
        done,
        updated,
        added,
        stale,
    })
}

pub(crate) async fn apply(ctx: &Ctx, order: Order) -> Result<Written, ApiError> {
    let space = ctx.space()?.id.clone();
    let trash = trash::folder(ctx)?;
    let caller = ctx.clone();
    ctx.files_as(Some(order.kind), move |files| {
        Ok(write(files, &caller, &trash, space, order))
    })
    .await?
}

/// Takes back one apply. A request the user edited since keeps those edits; one added then edited
/// stays.
pub(crate) async fn undo(ctx: &Ctx, done: Done) -> Result<(), ApiError> {
    let folder = trash::folder(ctx)?;
    let caller = ctx.clone();
    ctx.files_as(Some(ChangeKind::Restored), move |files| {
        Ok(revert(files, &caller, &folder, done))
    })
    .await??;
    trash::announce(&ctx.app);
    Ok(())
}

fn revert(
    files: &mut Workspace,
    ctx: &Ctx,
    folder: &std::path::Path,
    done: Done,
) -> Result<(), ApiError> {
    let mut saves = vec![];
    for (id, before, after) in done.changed {
        let Ok(entry) = files.get(&id) else {
            continue;
        };
        let doc = match entry.doc == after {
            true => before.as_ref().clone(),
            false => {
                merge_lines(&after, &entry.doc, &before)
                    .map_err(|error| ApiError::refused(error.to_string()))?
                    .doc
            }
        };
        saves.push(Save {
            id,
            doc,
            expected: Some(entry.revision.clone()),
        });
    }
    files.save_all(saves)?;
    let untouched: Vec<String> = done
        .added
        .iter()
        .filter(|(id, doc)| files.get(id).is_ok_and(|entry| entry.doc == *doc))
        .map(|one| one.0.clone())
        .collect();
    let mut gone = untouched;
    let (mut thrown, failure) = trash::throw(files, &gone, folder);
    if let Some(error) = failure {
        return Err(error.into());
    }
    trash::record(ctx, &thrown)?;
    // Innermost first, so an emptied parent is seen as empty.
    for id in done.folders.iter().rev() {
        if files.get(id).is_ok_and(|entry| entry.children.is_empty()) {
            gone = vec![id.clone()];
            (thrown, _) = trash::throw(files, &gone, folder);
            trash::record(ctx, &thrown)?;
        }
    }
    if files.get(&done.collection).is_ok() {
        let now = record_of(files, &done.collection)?.1.unwrap_or_default();
        put_record(files, &done.collection, Some(&taken_back(now, done.record)))?;
    }
    Ok(())
}

/// The record without what one apply wrote into it. What a later apply or the user changed since
/// stays, so that undoing two in any order ends where it began.
fn taken_back(
    mut now: CollectionSpec,
    (before, after): (CollectionSpec, CollectionSpec),
) -> CollectionSpec {
    if now.hash == after.hash {
        now.hash = before.hash;
        now.servers = before.servers;
        now.applied = before.applied;
    }
    if now.source == after.source {
        now.source = before.source;
    }
    if now.left_out == after.left_out {
        now.left_out = before.left_out;
    }
    now
}

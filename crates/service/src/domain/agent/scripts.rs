//! Which scripts still wait for the user's review. Text decides, not the item, so a script stays
//! sealed wherever it is copied to.

use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

use apivo_local::{Db, script_hash};
use apivo_model::{Collection, Event, Node};
use apivo_store::{
    Content, Doc, Kind, Tree, collection_to_model, content_yaml, new_id, parse_file,
};

use crate::{ApiError, App, ctx::Ctx};

fn events_in(collection: &Collection) -> Vec<&Event> {
    fn walk<'a>(nodes: &'a [Node], into: &mut Vec<&'a Event>) {
        for node in nodes {
            match node {
                Node::Folder(folder) => {
                    into.extend(&folder.events);
                    walk(&folder.nodes, into);
                }
                Node::Item(item) => into.extend(&item.events),
            }
        }
    }
    let mut events: Vec<_> = collection.events.iter().collect();
    walk(&collection.nodes, &mut events);
    events.retain(|event| !event.source.trim().is_empty());
    events
}

/// The text of every script the engine would run for this collection.
pub(super) fn sources_in(collection: &Collection) -> Vec<String> {
    let events = events_in(collection).into_iter();
    events.map(|event| event.source.clone()).collect()
}

/// The scripts of one item by when they run.
type Sources = BTreeMap<String, String>;

fn sources_of(doc: Doc) -> Sources {
    let tree = Tree {
        id: new_id(),
        doc: Arc::new(doc),
        children: vec![],
    };
    let model = collection_to_model(&tree);
    let events = events_in(&model).into_iter();
    events
        .map(|event| (format!("{:?}", event.listen), event.source.clone()))
        .collect()
}

/// The scripts as someone wrote them, without what the check table adds.
fn written(doc: &Doc) -> Sources {
    let mut doc = doc.clone();
    match &mut doc {
        Doc::Request(doc) => doc.checks.clear(),
        Doc::Folder(doc) => doc.checks.clear(),
        Doc::Collection(doc) => doc.checks.clear(),
        _ => {}
    }
    sources_of(doc)
}

/// An item whose content changes.
pub(crate) struct Changed<'a> {
    pub id: &'a str,
    pub old: Option<&'a Doc>,
    pub new: &'a Doc,
}

/// Scripts an agent wrote run sealed until the user reviews them. Text the user already ran stays
/// reviewed.
pub(super) fn note_agent_scripts(ctx: &Ctx, changed: &Changed<'_>) -> Result<(), ApiError> {
    note(ctx.db(), &ctx.space()?.id, changed, true)
}

fn note(db: &Db, workspace: &str, changed: &Changed<'_>, by_agent: bool) -> Result<(), ApiError> {
    let Changed { id, old, new } = changed;
    let before = old.cloned().map(sources_of).unwrap_or_default();
    let after = sources_of((*new).clone());
    if after
        .values()
        .all(|source| before.values().any(|one| one == source))
    {
        return Ok(());
    }
    let listed = db.agent_scripts(workspace)?;
    let has = |source: &String, reviewed: bool| {
        let hash = script_hash(source);
        listed
            .iter()
            .any(|one| one.reviewed == reviewed && one.hash == hash)
    };
    // Editing a script that waits for review is not reviewing it.
    let waits = before.values().any(|source| has(source, false));
    let (wrote, writes) = (old.map(written).unwrap_or_default(), written(new));
    for (phase, source) in &after {
        if before.values().any(|one| one == source) {
            continue;
        }
        let is_kept = writes.get(phase) == wrote.get(phase);
        if !writes.contains_key(phase) {
            // The app generated all of it from the check table.
            db.record_agent_script(workspace, source, true, "", "", false)?;
        } else if waits || (by_agent && !is_kept) {
            db.record_agent_script(workspace, source, false, id, new.name(), false)?;
        } else if is_kept && before.get(phase).is_some_and(|one| has(one, true)) {
            db.record_agent_script(workspace, source, true, "", "", false)?;
        }
    }
    Ok(())
}

/// Whoever changed these items, in the app or in an editor, a script waiting for review keeps
/// waiting.
pub(crate) fn follow_scripts<'a>(
    app: &App,
    workspace: &str,
    changed: impl Iterator<Item = Changed<'a>>,
) {
    let follow = || -> Result<(), ApiError> {
        if unreviewed(app.db(), workspace)?.is_empty() {
            return Ok(());
        }
        for one in changed {
            note(app.db(), workspace, &one, false)?;
        }
        Ok(())
    };
    if let Err(error) = follow() {
        let why = crate::diary::scrub(&error.message);
        app.diary()
            .note(&format!("could not follow scripts to review: {why}"));
    }
}

/// As [`follow_scripts`], for a request sent with edits that are not saved.
pub(crate) async fn follow_draft(ctx: &Ctx, id: &str, draft: Doc) -> Result<(), ApiError> {
    let workspace = ctx.space()?.id.clone();
    if ctx.agent.is_some() || unreviewed(ctx.db(), &workspace)?.is_empty() {
        return Ok(());
    }
    let wanted = id.to_owned();
    let saved = ctx
        .files(move |files| Ok(files.get(&wanted).ok().map(|entry| entry.doc.clone())))
        .await?;
    let changed = Changed {
        id,
        old: saved.as_deref(),
        new: &draft,
    };
    note(ctx.db(), &workspace, &changed, false)
}

pub(crate) fn unreviewed(db: &Db, workspace: &str) -> Result<HashSet<Vec<u8>>, ApiError> {
    let all = db.agent_scripts(workspace)?.into_iter();
    Ok(all
        .filter(|one| !one.reviewed)
        .map(|one| one.hash)
        .collect())
}

/// The scripts an item with this content runs, hashed. `None` when it cannot be read.
fn hashes_in(content: &Content) -> Option<HashSet<Vec<u8>>> {
    let kind = content.get("kind").cloned().unwrap_or_default();
    let Ok(kind) = serde_json::from_value::<Kind>(kind) else {
        return Some(HashSet::new());
    };
    if !content.contains_key("scripts") {
        return Some(HashSet::new());
    }
    let text = content_yaml(content).ok()?;
    let doc = parse_file(kind, text.as_bytes()).ok()?.doc;
    Some(
        sources_of(doc)
            .values()
            .map(|one| script_hash(one))
            .collect(),
    )
}

/// Whether `content` runs one of `scripts` that `before` does not.
pub(crate) fn adds_any_of(
    scripts: &HashSet<Vec<u8>>,
    content: &Content,
    before: Option<&Content>,
) -> bool {
    // What cannot be read is not known to be harmless.
    let Some(now) = hashes_in(content) else {
        return true;
    };
    let old = before.and_then(hashes_in).unwrap_or_default();
    now.difference(&old).any(|one| scripts.contains(one))
}

//! Scripts an agent wrote that wait for the user's review in the app. There they run sealed. Here
//! nothing seals them, so they do not run at all.

use std::collections::HashSet;

use anyhow::Result;
use apivo_local::script_hash;
use apivo_model::{Collection, Event, Node};
use apivo_shared::workspace::local_id;
use apivo_store::Workspace;

use crate::{fail::Fail, vault};

/// Fails when sending the requests `ids` of this collection would run such a script.
pub fn refuse(files: &Workspace, collection: &Collection, ids: &[String]) -> Result<()> {
    let Some(db) = vault::open()? else {
        return Ok(());
    };
    let mut waiting = db.agent_scripts(&local_id(&db, files)?)?;
    waiting.retain(|one| !one.reviewed);
    if waiting.is_empty() {
        return Ok(());
    }
    let ids = ids.iter().map(String::as_str).collect();
    let mut events: Vec<&Event> = vec![];
    if gather(&collection.nodes, &ids, &mut events) {
        events.extend(&collection.events);
    }
    let hashes: HashSet<Vec<u8>> = events
        .into_iter()
        .map(|event| script_hash(&event.source))
        .collect();
    match waiting.iter().find(|one| hashes.contains(&one.hash)) {
        Some(one) => Err(Fail::refused(format!(
            "an agent wrote the script of \"{}\" and nobody has reviewed it yet. Open the item in \
             the app and review the script, then run this command again",
            one.name
        ))
        .into()),
        None => Ok(()),
    }
}

/// Whether one of `ids` is in here. Its scripts and those of the folders above it are added.
fn gather<'a>(nodes: &'a [Node], ids: &HashSet<&str>, into: &mut Vec<&'a Event>) -> bool {
    let mut has_any = false;
    for node in nodes {
        let (runs, events) = match node {
            Node::Folder(folder) => (gather(&folder.nodes, ids, into), &folder.events),
            Node::Item(item) => {
                let runs = item.id.as_deref().is_some_and(|id| ids.contains(id));
                (runs, &item.events)
            }
        };
        if runs {
            into.extend(events);
            has_any = true;
        }
    }
    has_any
}

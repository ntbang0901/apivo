//! Importing data from other apps and API descriptions: the part the app and the command line do
//! alike.

mod archive;
pub mod data;
pub(crate) mod diagnose;
pub mod files;
pub mod gather;
pub mod git;
pub mod note;
mod page;
pub mod plan;
pub mod web;
pub mod writer;

pub use page::saved_address;

use std::{
    collections::BTreeSet,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use apivo_exchange::{ENVIRONMENT_ID, Format};
use apivo_store::{Doc, EnvironmentDoc, GLOBALS, Kind, Tree, VariableDoc, Workspace};
use tokio::sync::Notify;

/// Stops both the network waits and the reading on a separate thread.
#[derive(Default)]
pub struct Stop {
    flag: AtomicBool,
    signal: Notify,
}

impl Stop {
    pub fn stop(&self) {
        self.flag.store(true, Ordering::Relaxed);
        self.signal.notify_one();
    }

    pub fn is_stopped(&self) -> bool {
        self.flag.load(Ordering::Relaxed)
    }

    pub async fn stopped(&self) {
        self.signal.notified().await;
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Every format that can be imported.
pub fn formats() -> impl Iterator<Item = &'static dyn Format> {
    let known = [apivo_exchange::formats(), apivo_spec::formats()];
    known.into_iter().flatten().copied()
}

/// Variable names of every environment in the workspace.
pub fn environment_variables(files: &Workspace) -> BTreeSet<String> {
    let entries = files
        .environments()
        .iter()
        .filter_map(|id| files.get(id).ok());
    let variables = entries.filter_map(|entry| match entry.doc.as_ref() {
        Doc::Environment(doc) => Some(&doc.variables),
        _ => None,
    });
    variables.flatten().map(|one| one.name.clone()).collect()
}

/// An editable copy of an item in the tree.
pub fn doc_mut(tree: &mut Tree) -> &mut Doc {
    Arc::make_mut(&mut tree.doc)
}

/// A collection in the workspace that the import is another version of.
pub fn same_collection(tree: &Tree, files: &Workspace) -> Option<String> {
    let entry = files.get(&tree.id).ok()?;
    (entry.kind == Kind::Collection).then(|| entry.id.clone())
}

/// Environments rarely have IDs, so the same name also counts as the same environment. `name` is
/// the name it will get in the workspace.
pub fn same_environment(doc: &EnvironmentDoc, name: &str, files: &Workspace) -> Option<String> {
    let is_same_id = |id: &&String| Some(id.as_str()) == old_id(doc);
    let is_same_name = |id: &&String| {
        files
            .get(id)
            .is_ok_and(|entry| entry.doc.name() == name && entry.problem.is_none())
    };
    let known = files.environments();
    known
        .iter()
        .find(is_same_id)
        .or_else(|| known.iter().find(is_same_name))
        .cloned()
}

pub fn old_id(doc: &EnvironmentDoc) -> Option<&str> {
    doc.extra
        .get(ENVIRONMENT_ID)?
        .as_str()
        .filter(|id| !id.is_empty())
}

pub fn globals(files: &Workspace) -> Vec<VariableDoc> {
    match files.get(GLOBALS).map(|entry| entry.doc.as_ref()) {
        Ok(Doc::Environment(doc)) => doc.variables.clone(),
        _ => vec![],
    }
}

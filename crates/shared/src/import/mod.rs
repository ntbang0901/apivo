//! Nhập dữ liệu của app khác và tài liệu mô tả API: phần app và dòng lệnh làm giống nhau.

mod archive;
pub mod data;
mod diagnose;
pub mod files;
pub mod gather;
pub mod git;
pub mod note;
mod page;
pub mod plan;
pub mod web;
pub mod writer;

use std::{
    collections::BTreeSet,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use s1post_exchange::{ENVIRONMENT_ID, Format};
use s1post_store::{Doc, EnvironmentDoc, GLOBALS, Kind, Tree, VariableDoc, Workspace};
use tokio::sync::Notify;

/// Lệnh dừng cho cả phần chờ mạng lẫn phần đang đọc ở luồng riêng.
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

/// Mọi định dạng nhập được.
pub fn formats() -> impl Iterator<Item = &'static dyn Format> {
    let known = [s1post_exchange::formats(), s1post_spec::formats()];
    known.into_iter().flatten().copied()
}

/// Tên biến của mọi môi trường đang có trong workspace.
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

/// Bản có thể sửa của một phần tử trong cây.
pub fn doc_mut(tree: &mut Tree) -> &mut Doc {
    Arc::make_mut(&mut tree.doc)
}

/// Collection đang có trong workspace mà bản nhập là một phiên bản khác của nó.
pub fn same_collection(tree: &Tree, files: &Workspace) -> Option<String> {
    let entry = files.get(&tree.id).ok()?;
    (entry.kind == Kind::Collection).then(|| entry.id.clone())
}

/// Môi trường ít khi có ID, nên cùng tên cũng coi là cùng một môi trường. `name` là tên nó sẽ mang
/// trong workspace.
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

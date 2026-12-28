//! Asks Git when a file was created and changed.

use std::{path::Path, time::Duration};

use s1post_git::{Git, SHORT};
use serde::Serialize;
use ts_rs::TS;

/// Huge repositories may take long; the user is only glancing, so do not wait.
const PATIENCE: Duration = Duration::from_secs(4);
/// Counting commits up to this is enough.
const MOST: usize = 10_000;

#[derive(Serialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
pub(crate) enum GitFacts {
    /// The file is in no repository.
    Outside,
    /// Git is not installed, answered too slowly, or refuses to read this repository.
    Unknown,
    /// In a repository but never committed.
    New,
    Tracked {
        created: Commit,
        changed: Commit,
        #[ts(type = "number")]
        commits: usize,
    },
}

#[derive(Clone, Serialize, TS)]
pub(crate) struct Commit {
    id: String,
    /// Unix milliseconds.
    #[ts(type = "number")]
    at: i64,
    author: String,
    title: String,
}

pub(super) fn read(path: &Path) -> GitFacts {
    let (Some(_), Some(dir)) = (Git::repo_of(path), path.parent()) else {
        return GitFacts::Outside;
    };
    let git = Git::new(dir).with_patience(PATIENCE);
    let Ok(log) = git.log(&[&path.to_string_lossy()], MOST, true) else {
        return GitFacts::Unknown;
    };
    let commits: Vec<Commit> = log.iter().map(commit).collect();
    match (commits.first(), commits.last()) {
        (Some(changed), Some(created)) => GitFacts::Tracked {
            created: created.clone(),
            changed: changed.clone(),
            commits: commits.len(),
        },
        _ => GitFacts::New,
    }
}

fn commit(found: &s1post_git::Commit) -> Commit {
    Commit {
        id: found.id.chars().take(SHORT).collect(),
        at: found.at,
        author: found.author.clone(),
        title: found.title.clone(),
    }
}

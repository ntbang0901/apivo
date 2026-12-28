//! Runs the user's own `git`, so their settings, SSH keys and credential helper work right away.
//!
//! The whole app calls git only through here. No command may stop to ask, run hooks, or run a program
//! that settings inside the repository point to.

mod error;
mod files;
mod history;
mod refs;
mod run;
mod status;
mod web;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

pub use error::{Error, Trouble, hide_passwords};
pub use history::{Commit, Touched};
pub use refs::{Branch, Remote, RemoteRefs, Tracked};
pub use run::{Limit, command};
pub use status::{FileStatus, Status};
pub use web::{gitlab_page, project_page, request_page, request_page_from, request_start};

/// A folder being worked on with git. Paths given to commands are relative to it.
#[derive(Clone, Debug)]
pub struct Git {
    dir: PathBuf,
    /// Replaces the user's git config, for tests.
    config: Option<PathBuf>,
    /// The longest wait for commands that only work locally.
    patience: Duration,
}

/// The command waiting for a merge or rebase to finish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfinished {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

impl Git {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            config: None,
            patience: run::LOCAL,
        }
    }

    #[must_use]
    pub fn with_config(mut self, config: Option<PathBuf>) -> Self {
        self.config = config;
        self
    }

    #[must_use]
    pub fn with_patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The nearest folder, itself included, that git manages. Runs no command, because calling `git` on a
    /// Mac without the command line tools pops up an install dialog.
    pub fn repo_of(dir: &Path) -> Option<PathBuf> {
        dir.ancestors()
            .find(|dir| dir.join(".git").exists())
            .map(Path::to_owned)
    }

    /// The current branch, read straight from the file to avoid running a command.
    pub fn branch_of(dir: &Path) -> Option<String> {
        let repo = Self::repo_of(dir)?;
        let head = std::fs::read_to_string(git_dir(&repo)?.join("HEAD")).ok()?;
        let head = head.trim();
        Some(match head.strip_prefix("ref: refs/heads/") {
            Some(branch) => branch.to_owned(),
            None => head.chars().take(SHORT).collect(),
        })
    }

    /// The path from the repository root to this folder, with a trailing `/`, or empty at the root.
    pub fn prefix(&self) -> Result<String, Error> {
        Ok(self
            .text(&["rev-parse", "--show-prefix"])?
            .trim_end()
            .to_owned())
    }

    pub fn unfinished(&self) -> Option<Unfinished> {
        let dir = git_dir(&Self::repo_of(&self.dir)?)?;
        let has = |name: &str| dir.join(name).exists();
        if has("rebase-merge") || has("rebase-apply") {
            Some(Unfinished::Rebase)
        } else if has("MERGE_HEAD") {
            Some(Unfinished::Merge)
        } else if has("CHERRY_PICK_HEAD") {
            Some(Unfinished::CherryPick)
        } else if has("REVERT_HEAD") {
            Some(Unfinished::Revert)
        } else {
            None
        }
    }

    /// The value of a config entry, `None` when unset.
    pub fn setting(&self, key: &str) -> Option<String> {
        let value = self.text(&["config", "--get", key]).ok()?;
        Some(value.trim_end().to_owned())
    }

    /// Sets a config entry for this repository only.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), Error> {
        self.text(&["config", key, value]).map(drop)
    }
}

/// Length of an abbreviated commit id.
pub const SHORT: usize = 7;

fn git_dir(repo: &Path) -> Option<PathBuf> {
    let git = repo.join(".git");
    if !git.is_file() {
        return Some(git);
    }
    // Worktrees and submodules only have a file pointing to the real place.
    let text = std::fs::read_to_string(git).ok()?;
    Some(repo.join(text.strip_prefix("gitdir:")?.trim()))
}

//! The workspace's Git: see changes per request, commit only the workspace's part, pull and push,
//! resolve conflicts field by field.
//!
//! Never pushes, pulls or switches branches on its own: each is a separate call the user clicks.

mod branches;
mod changes;
mod commit;
mod company;
mod conflict;
mod discard;
mod setup;
mod sync;

use std::path::{Path, PathBuf};

use apivo_git::{Error as GitError, Git, Status, Unfinished};
use apivo_store::Workspace;
use serde::Serialize;
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    route::{Nothing, Route},
};

pub(crate) use changes::{FileChange, group_file, homes, method_of};
pub(crate) use commit::committing;

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = vec![Route::new("git.status", status)];
    routes.extend(changes::routes());
    routes.extend(commit::routes());
    routes.extend(discard::routes());
    routes.extend(sync::routes());
    routes.extend(conflict::routes());
    routes.extend(setup::routes());
    routes.extend(branches::routes());
    routes
}

/// The repository holding the open workspace.
struct Repo {
    git: Git,
    /// The workspace directory.
    root: PathBuf,
    /// Path from the repository root to the workspace, empty or ending in `/`.
    prefix: String,
}

impl Repo {
    /// `None` when the workspace is in no repository.
    fn find(root: &Path, config: Option<PathBuf>) -> Result<Option<Self>, GitError> {
        if Git::repo_of(root).is_none() {
            return Ok(None);
        }
        let git = Git::new(root).with_config(config);
        let prefix = git.prefix()?;
        Ok(Some(Self {
            git,
            root: root.to_owned(),
            prefix,
        }))
    }

    fn open(ctx: &Ctx) -> Result<Self, ApiError> {
        Self::find(&ctx.space()?.root, ctx.app.git_config())?.ok_or_else(|| {
            ApiError::refused("this workspace is not in a Git repository. Initialize Git first")
        })
    }

    /// The workspace path of a repository path, `None` when outside.
    fn inside<'a>(&self, path: &'a str) -> Option<&'a str> {
        path.strip_prefix(&self.prefix)
    }
}

/// A path the app writes, relative to the workspace.
fn is_own(path: &str) -> bool {
    let is_under = |own: &&str| {
        let rest = path.strip_prefix(*own);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    apivo_store::is_manifest_path(path)
        || path == apivo_store::SHARED_FILE
        || path == apivo_store::EARLIER_SHARED_FILE
        || Workspace::ITEM_PATHS
            .iter()
            .chain([&apivo_store::MONITORS])
            .any(is_under)
}

/// An unused file name next to `path`.
fn free_path(root: &Path, path: &str) -> String {
    let (stem, end) = path.rsplit_once('.').unwrap_or((path, "yaml"));
    (2..)
        .map(|number| format!("{stem}-{number}.{end}"))
        .find(|path| !root.join(path).exists())
        .unwrap_or_else(|| path.to_owned())
}

/// Does repository work on a separate thread, since git can be slow.
async fn with_repo<T: Send + 'static>(
    ctx: &Ctx,
    work: impl FnOnce(&Ctx, Repo) -> Result<T, ApiError> + Send + 'static,
) -> Result<T, ApiError> {
    ctx.blocking(move |ctx| work(ctx, Repo::open(ctx)?)).await
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum GitState {
    /// Git is not installed.
    Missing,
    /// The workspace is in no repository.
    None,
    Ready,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum GitOperation {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

impl From<Unfinished> for GitOperation {
    fn from(unfinished: Unfinished) -> Self {
        match unfinished {
            Unfinished::Merge => Self::Merge,
            Unfinished::Rebase => Self::Rebase,
            Unfinished::CherryPick => Self::CherryPick,
            Unfinished::Revert => Self::Revert,
        }
    }
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct RemoteView {
    name: String,
    url: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct GitStatus {
    state: GitState,
    /// `null` when on a commit rather than a branch.
    branch: Option<String>,
    /// Current commit, short. `null` when there is none.
    head: Option<String>,
    upstream: Option<String>,
    ahead: u32,
    behind: u32,
    /// A merge or rebase in progress.
    operation: Option<GitOperation>,
    changes: Vec<FileChange>,
    /// Changed files outside the workspace directory. Never part of the app's commits.
    outside: u32,
    /// Those among them already staged.
    staged_outside: u32,
    conflicts_outside: u32,
    remotes: Vec<RemoteView>,
}

impl GitStatus {
    fn only(state: GitState) -> Self {
        Self {
            state,
            branch: None,
            head: None,
            upstream: None,
            ahead: 0,
            behind: 0,
            operation: None,
            changes: vec![],
            outside: 0,
            staged_outside: 0,
            conflicts_outside: 0,
            remotes: vec![],
        }
    }
}

async fn status(ctx: Ctx, _: Nothing) -> Result<GitStatus, ApiError> {
    ctx.blocking(|ctx| {
        let found = Repo::find(&ctx.space()?.root, ctx.app.git_config());
        let repo = match found {
            Ok(Some(repo)) => repo,
            Ok(None) => return Ok(GitStatus::only(GitState::None)),
            Err(GitError::Missing) => return Ok(GitStatus::only(GitState::Missing)),
            Err(error) => return Err(error.into()),
        };
        let status = repo.git.status()?;
        read_status(ctx, &repo, &status)
    })
    .await
}

fn read_status(ctx: &Ctx, repo: &Repo, status: &Status) -> Result<GitStatus, ApiError> {
    let found = changes::collect(ctx, repo, status)?;
    let outside = status
        .files
        .iter()
        .filter(|file| repo.inside(&file.path).is_none());
    let count = |wanted: fn(&apivo_git::FileStatus) -> bool| {
        u32::try_from(outside.clone().filter(|file| wanted(file)).count()).unwrap_or(u32::MAX)
    };
    let remotes = repo.git.remotes()?.into_iter().map(|remote| RemoteView {
        name: remote.name,
        url: remote.url,
    });
    Ok(GitStatus {
        state: GitState::Ready,
        branch: status.branch.clone(),
        head: status
            .head
            .as_ref()
            .map(|head| head.chars().take(apivo_git::SHORT).collect()),
        upstream: status.upstream.clone(),
        ahead: status.ahead,
        behind: status.behind,
        operation: repo.git.unfinished().map(GitOperation::from),
        changes: found.into_iter().map(|item| item.change).collect(),
        outside: count(|_| true),
        staged_outside: count(|file| !file.conflict && !matches!(file.index, '.' | '?')),
        conflicts_outside: count(|file| file.conflict),
        remotes: remotes.collect(),
    })
}

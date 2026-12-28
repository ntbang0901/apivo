//! Deleting a branch, and creating it again where it was when the user undoes.

use std::time::Duration;

use s1post_git::{Branch, Limit, Tracked};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Repo, with_repo};
use crate::{ApiError, ctx::Ctx, route::Route};

const NETWORK: Duration = Duration::from_secs(120);

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("git.branchLoss", loss),
        Route::new("git.deleteBranch", delete),
        Route::new("git.restoreBranch", restore),
    ]
}

#[derive(Deserialize, TS)]
struct BranchName {
    name: String,
}

/// What deleting a branch would lose.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct BranchLoss {
    /// Some commit is held by no other branch or tag.
    unmerged: bool,
    /// Like `unmerged` when the remote branch is deleted too.
    unmerged_with_remote: bool,
    /// The branch of the same name on a remote, such as `origin/fix`.
    upstream: Option<String>,
}

/// Only a local branch can be deleted, and not one open somewhere. Check first, as the remote branch
/// goes before the local one.
fn deletable(repo: &Repo, name: &str) -> Result<Branch, ApiError> {
    let all = repo.git.branches()?;
    let found = all.into_iter().find(|one| !one.remote && one.name == name);
    match found {
        None => Err(ApiError::not_found(format!(
            "there is no local branch {name}"
        ))),
        Some(one) if one.current => Err(ApiError::refused(
            "you are on this branch. Switch to another one first",
        )),
        Some(_) if repo.git.is_checked_out(name)? => Err(ApiError::refused(
            "this branch is open in another folder of this repository",
        )),
        Some(one) => Ok(one),
    }
}

async fn loss(ctx: Ctx, params: BranchName) -> Result<BranchLoss, ApiError> {
    with_repo(&ctx, move |_, repo| {
        deletable(&repo, &params.name)?;
        let head = repo.git.head_of(&params.name)?;
        let tracked = repo.git.tracked(&params.name);
        let leaving = tracked.as_ref();
        let mut unmerged_with_remote = !repo.git.is_held(&params.name, &head, leaving)?;
        // The remote branch may be ahead of the local one.
        if let Some(tracked) = leaving {
            unmerged_with_remote |= !repo.git.is_held(&params.name, &tracked.head, leaving)?;
        }
        Ok(BranchLoss {
            unmerged: !repo.git.is_held(&params.name, &head, None)?,
            unmerged_with_remote,
            upstream: tracked.map(|one| one.name()),
        })
    })
    .await
}

#[derive(Deserialize, TS)]
struct DeleteBranch {
    name: String,
    /// Also delete the branch of the same name on the remote.
    remote: bool,
    /// Named by the caller, so `git.stop` can stop it.
    job: String,
}

/// Enough to create it again as it was.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct DeletedBranch {
    head: String,
    /// The branch it was following.
    upstream: Option<String>,
    /// The tip of the remote branch, when that one was deleted too.
    remote_head: Option<String>,
}

async fn delete(ctx: Ctx, params: DeleteBranch) -> Result<DeletedBranch, ApiError> {
    with_repo(&ctx, move |ctx, repo| {
        let branch = deletable(&repo, &params.name)?;
        let head = repo.git.head_of(&params.name)?;
        let tracked = repo.git.tracked(&params.name);
        let mut remote_head = None;
        // Pushing to the remote can fail, so do it before deleting the local branch.
        if params.remote {
            let Some(tracked) = &tracked else {
                return Err(ApiError::refused(
                    "this branch has no branch of the same name on a remote",
                ));
            };
            online(ctx, &params.job, |limit| {
                repo.git.delete_remote_branch(tracked, limit)
            })?;
            remote_head = Some(tracked.head.clone());
        }
        if let Err(refused) = repo.git.delete_branch(&params.name) {
            // A rebase or bisect in progress holds the branch, which git only says now.
            if let (Some(commit), Some(tracked)) = (&remote_head, &tracked) {
                online(ctx, &params.job, |limit| {
                    repo.git
                        .push_back(&tracked.remote, &tracked.branch, commit, limit)
                })
                .map_err(|error| {
                    ApiError::refused(format!(
                        "{} is gone from the remote, while the local branch stays: {refused}. \
                         Pushing it back failed: {error}",
                        tracked.name()
                    ))
                })?;
            }
            return Err(refused.into());
        }
        Ok(DeletedBranch {
            head,
            upstream: tracked.as_ref().map(Tracked::name).or(branch.upstream),
            remote_head,
        })
    })
    .await
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
struct RestoreBranch {
    name: String,
    head: String,
    upstream: Option<String>,
    /// When set, the remote branch was deleted too and has to be pushed back at this commit.
    remote_head: Option<String>,
    job: String,
}

async fn restore(ctx: Ctx, params: RestoreBranch) -> Result<(), ApiError> {
    let is_commit = |id: &String| !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit());
    if !is_commit(&params.head) || !params.remote_head.iter().all(is_commit) {
        return Err(ApiError::invalid("not a commit"));
    }
    with_repo(&ctx, move |ctx, repo| {
        repo.git.restore_branch(&params.name, &params.head)?;
        let Some(upstream) = &params.upstream else {
            return Ok(());
        };
        if let Some(commit) = &params.remote_head {
            let remote = upstream
                .strip_suffix(&params.name)
                .and_then(|rest| rest.strip_suffix('/'))
                .ok_or_else(|| ApiError::invalid("not a branch on a remote"))?;
            online(ctx, &params.job, |limit| {
                repo.git.push_back(remote, &params.name, commit, limit)
            })?;
            return Ok(repo.git.follow(&params.name, upstream)?);
        }
        // The followed branch may be long gone. The branch just created is still what the user needs.
        let _ = repo.git.follow(&params.name, upstream);
        Ok(())
    })
    .await
}

/// A command that talks to the remote, stoppable with `git.stop`.
fn online(
    ctx: &Ctx,
    job: &str,
    run: impl FnOnce(Limit<'_>) -> Result<(), s1post_git::Error>,
) -> Result<(), ApiError> {
    let stop = ctx.app.clones().begin(job);
    let done = run(Limit {
        timeout: NETWORK,
        stop: Some(&stop),
    });
    ctx.app.clones().finish(job);
    Ok(done?)
}

//! Pulls from and pushes to the remote with the user's existing git configuration and credentials.

use std::{sync::atomic::AtomicBool, time::Duration};

use s1post_git::{Limit, Trouble, Unfinished};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Repo, conflict, setup, with_repo};
use crate::{ApiError, route::Route};

const NETWORK: Duration = Duration::from_secs(120);

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("git.pull", pull),
        Route::new("git.push", push),
        Route::new("git.fetch", fetch),
        Route::new("git.stop", stop),
    ]
}

#[derive(Deserialize, TS)]
struct GitJob {
    /// A name set by the caller, to stop with `git.stop`.
    job: String,
}

/// Returns what the server said.
fn online(repo: &Repo, args: &[&str], stop: &AtomicBool) -> Result<String, s1post_git::Error> {
    let limit = Limit {
        timeout: NETWORK,
        stop: Some(stop),
    };
    repo.git.run_heard(args, limit)
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct Pulled {
    /// New commits.
    pub commits: u32,
    /// Items both sides edited that the app merged itself.
    pub merged: u32,
    /// Places still waiting for the user.
    pub conflicts: u32,
}

async fn pull(ctx: crate::ctx::Ctx, params: GitJob) -> Result<Pulled, ApiError> {
    with_repo(&ctx, move |ctx, repo| {
        if repo.git.unfinished().is_some() {
            return Err(ApiError::refused(
                "the previous merge is unfinished. Finish or abort it before pulling",
            ));
        }
        let status = repo.git.status()?;
        if status.upstream.is_none() {
            return Err(ApiError::refused(
                "this branch does not track a remote branch. Push once to set it",
            ));
        }
        let before = head(&repo)?;
        // Without a configured strategy recent git stops to ask, so choose merge.
        let rebases = repo
            .git
            .setting("pull.rebase")
            .is_some_and(|value| value != "false");
        let mut args = vec!["pull"];
        if !rebases {
            args.extend(["--no-edit"]);
            if repo.git.setting("pull.rebase").is_none() {
                args.push("--no-rebase");
            }
        }
        let stop = ctx.app.clones().begin(&params.job);
        let pulled = online(&repo, &args, &stop);
        ctx.app.clones().finish(&params.job);
        let mut merged = 0;
        let mut conflicts = 0;
        if let Err(error) = pulled {
            if error.trouble() != Trouble::Conflict && repo.git.unfinished().is_none() {
                return Err(error.into());
            }
            (merged, conflicts) = conflict::settle(ctx, &repo)?;
        }
        ctx.space()?.edit(&ctx.app, |files| {
            files.reload()?;
            files.reload_manifest()
        })?;
        Ok(Pulled {
            commits: count_new(&repo, before.as_deref())?,
            merged,
            conflicts,
        })
    })
    .await
}

fn head(repo: &Repo) -> Result<Option<String>, ApiError> {
    Ok(repo.git.status()?.head)
}

fn count_new(repo: &Repo, before: Option<&str>) -> Result<u32, ApiError> {
    let range = match (before, repo.git.unfinished()) {
        // During a rebase HEAD says nothing yet.
        (_, Some(Unfinished::Rebase)) | (None, _) => return Ok(0),
        (Some(before), _) => format!("{before}..HEAD"),
    };
    let out = repo
        .git
        .run(&["rev-list", "--count", &range, "--"], Limit::default())?;
    Ok(String::from_utf8_lossy(&out).trim().parse().unwrap_or(0))
}

#[derive(Serialize, TS)]
struct Pushed {
    branch: String,
    remote: String,
}

async fn push(ctx: crate::ctx::Ctx, params: GitJob) -> Result<Pushed, ApiError> {
    with_repo(&ctx, move |ctx, repo| {
        let status = repo.git.status()?;
        let Some(branch) = status.branch else {
            return Err(ApiError::refused(
                "not on any branch. Switch to a branch, then push",
            ));
        };
        if status.head.is_none() {
            return Err(ApiError::refused("there is no commit to push"));
        }
        let remotes = repo.git.remotes()?;
        let remote = remotes
            .iter()
            .find(|remote| remote.name == "origin")
            .or(remotes.first())
            .ok_or_else(|| ApiError::refused("there is no remote yet. Add one first"))?;
        // A branch tracking a remote branch lets git push where the user set it.
        let args: &[&str] = match status.upstream {
            Some(_) => &["push"],
            None => &["push", "--set-upstream", &remote.name, &branch],
        };
        let stop = ctx.app.clones().begin(&params.job);
        let pushed = online(&repo, args, &stop);
        ctx.app.clones().finish(&params.job);
        setup::remember_page(ctx, &remote.url, &branch, &pushed?)?;
        Ok(Pushed {
            remote: status
                .upstream
                .as_deref()
                .and_then(|upstream| upstream.split_once('/'))
                .map_or_else(|| remote.name.clone(), |(name, _)| name.to_owned()),
            branch,
        })
    })
    .await
}

/// Asks the remote what is new without changing files.
async fn fetch(ctx: crate::ctx::Ctx, params: GitJob) -> Result<(), ApiError> {
    with_repo(&ctx, move |ctx, repo| {
        if repo.git.remotes()?.is_empty() {
            return Err(ApiError::refused("there is no remote yet. Add one first"));
        }
        let stop = ctx.app.clones().begin(&params.job);
        let fetched = online(&repo, &["fetch", "--quiet"], &stop);
        ctx.app.clones().finish(&params.job);
        fetched?;
        Ok(())
    })
    .await
}

async fn stop(ctx: crate::ctx::Ctx, params: GitJob) -> Result<(), ApiError> {
    ctx.app.clones().stop(&params.job);
    Ok(())
}

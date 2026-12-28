//! Initializes repositories, sets remotes, switches and creates branches.

use std::fs;

use s1post_git::{
    Git, Limit, gitlab_page, hide_passwords, project_page, request_page, request_page_from,
    request_start,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Repo, with_repo};
use crate::{ApiError, ctx::Ctx, route::Nothing, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("git.init", init),
        Route::new("git.addRemote", add_remote),
        Route::new("git.branches", branches),
        Route::new("git.switch", switch),
        Route::new("git.requestPage", page),
    ]
}

/// Generated files and files holding keys, which should not go into Git.
const IGNORED: &str = "# Operating system files and the app's temporary files
.DS_Store
Thumbs.db
.s1post-*
!.s1post-scan
# Environment files often hold real keys
.env
.env.*
!.env.example
*.pem
*.key
*.pfx
";

async fn init(ctx: Ctx, _: Nothing) -> Result<(), ApiError> {
    ctx.blocking(|ctx| {
        let root = ctx.space()?.root.clone();
        if Git::repo_of(&root).is_some() {
            return Err(ApiError::refused(
                "this workspace is already in a Git repository",
            ));
        }
        let git = Git::new(&root).with_config(ctx.app.git_config());
        let mut args = vec![];
        if git.setting("init.defaultBranch").is_none() {
            args.extend(["-c", "init.defaultBranch=main"]);
        }
        args.extend(["init", "--quiet"]);
        git.run(&args, Limit::default())?;
        let ignore = root.join(".gitignore");
        if !ignore.exists() {
            fs::write(&ignore, IGNORED).map_err(|error| {
                ApiError::refused(format!("could not write .gitignore: {error}"))
            })?;
        }
        Ok(())
    })
    .await
}

#[derive(Deserialize, TS)]
struct AddRemote {
    url: String,
}

/// Sets the address of the `origin` remote.
async fn add_remote(ctx: Ctx, params: AddRemote) -> Result<(), ApiError> {
    let url = params.url.trim().to_owned();
    if url.is_empty() || url.starts_with('-') || url.contains(char::is_whitespace) {
        return Err(ApiError::invalid("the Git address is not valid"));
    }
    with_repo(&ctx, move |_, repo| {
        let has_origin = repo
            .git
            .remotes()?
            .iter()
            .any(|remote| remote.name == "origin");
        let command = if has_origin { "set-url" } else { "add" };
        repo.git
            .run(&["remote", command, "origin", &url], Limit::default())?;
        Ok(())
    })
    .await
}

#[derive(Serialize, TS)]
struct BranchView {
    name: String,
    current: bool,
    /// Only on the remote; this machine has no matching branch.
    remote: bool,
}

async fn branches(ctx: Ctx, _: Nothing) -> Result<Vec<BranchView>, ApiError> {
    with_repo(&ctx, |_, repo| {
        let all = repo.git.branches()?;
        let local: Vec<&str> = all
            .iter()
            .filter(|branch| !branch.remote)
            .map(|branch| branch.name.as_str())
            .collect();
        let has_local = |name: &str| {
            name.split_once('/')
                .is_some_and(|(_, name)| local.contains(&name))
        };
        let shown = all
            .iter()
            .filter(|branch| !branch.remote || !has_local(&branch.name));
        Ok(shown
            .map(|branch| BranchView {
                name: branch.name.clone(),
                current: branch.current,
                remote: branch.remote,
            })
            .collect())
    })
    .await
}

#[derive(Deserialize, TS)]
struct SwitchBranch {
    name: String,
    /// Creates a branch from the current point.
    create: bool,
}

fn check_name(repo: &Repo, name: &str) -> Result<(), ApiError> {
    let ok = !name.starts_with('-')
        && repo
            .git
            .run(&["check-ref-format", "--branch", name], Limit::default())
            .is_ok();
    if !ok {
        return Err(ApiError::invalid(format!(
            "“{name}” cannot be a branch name: avoid spaces and ~ ^ : ? * ["
        )));
    }
    Ok(())
}

async fn switch(ctx: Ctx, params: SwitchBranch) -> Result<(), ApiError> {
    let name = params.name.trim().to_owned();
    with_repo(&ctx, move |ctx, repo| {
        check_name(&repo, &name)?;
        let is_remote = repo
            .git
            .branches()?
            .iter()
            .any(|branch| branch.remote && branch.name == name);
        let args: &[&str] = match (params.create, is_remote) {
            (true, _) => &["switch", "-c", &name],
            (false, true) => &["switch", "--track", &name],
            (false, false) => &["switch", &name],
        };
        repo.git.run(args, Limit::writing())?;
        ctx.space()?.edit(&ctx.app, |files| {
            files.reload()?;
            files.reload_manifest()
        })?;
        Ok(())
    })
    .await
}

/// Where what the server said on push is kept.
const REQUEST_START: &str = "git.requestStart";

#[derive(Serialize, Deserialize)]
struct RequestStart {
    remote: String,
    start: String,
}

/// Remembers the merge request page the server printed, since a self-hosted server's name does not
/// tell its kind.
pub(super) fn remember_page(
    ctx: &Ctx,
    remote: &str,
    branch: &str,
    said: &str,
) -> Result<(), ApiError> {
    let Some(start) = request_start(said, branch) else {
        return Ok(());
    };
    let known = serde_json::to_value(RequestStart {
        remote: hide_passwords(remote),
        start,
    })?;
    Ok(ctx
        .db()
        .set_state(&ctx.space()?.id, REQUEST_START, Some(&known))?)
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct RequestPage {
    url: String,
    /// `false` when only the repository page is known and the user must open the merge request
    /// there.
    is_form: bool,
}

/// The merge request page of the current branch. `null` when the remote has no web page.
async fn page(ctx: Ctx, _: Nothing) -> Result<Option<RequestPage>, ApiError> {
    with_repo(&ctx, |ctx, repo| {
        let status = repo.git.status()?;
        let remotes = repo.git.remotes()?;
        let remote = remotes
            .iter()
            .find(|remote| remote.name == "origin")
            .or(remotes.first());
        let (Some(branch), Some(remote)) = (status.branch, remote) else {
            return Ok(None);
        };
        let saved = ctx.db().state(&ctx.space()?.id, REQUEST_START)?;
        let told = saved
            .and_then(|saved| serde_json::from_value::<RequestStart>(saved).ok())
            .filter(|told| told.remote == hide_passwords(&remote.url));
        let runs_gitlab = || {
            let top = Git::repo_of(&repo.root);
            top.is_some_and(|top| top.join(".gitlab-ci.yml").is_file())
        };
        let form = told
            .map(|told| request_page_from(&told.start, &branch))
            .or_else(|| request_page(&remote.url, &branch))
            .or_else(|| gitlab_page(&remote.url, &branch).filter(|_| runs_gitlab()));
        Ok(match form {
            Some(url) => Some(RequestPage { url, is_form: true }),
            None => project_page(&remote.url).map(|url| RequestPage {
                url,
                is_form: false,
            }),
        })
    })
    .await
}

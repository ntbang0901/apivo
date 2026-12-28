//! Xóa nhánh, và tạo lại đúng chỗ cũ khi người dùng hoàn tác.

use std::time::Duration;

use s1post_git::{Limit, Tracked};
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

/// Xóa nhánh thì mất những gì.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct BranchLoss {
    /// Có commit không còn nhánh hay tag nào giữ.
    unmerged: bool,
    /// Như `unmerged` khi xóa cả nhánh trên remote.
    unmerged_with_remote: bool,
    /// Nhánh cùng tên trên remote, như `origin/fix`.
    upstream: Option<String>,
}

/// Chỉ xóa được nhánh ở máy, và không phải nhánh đang đứng.
fn check_deletable(repo: &Repo, name: &str) -> Result<(), ApiError> {
    let all = repo.git.branches()?;
    let found = all.iter().find(|one| !one.remote && one.name == name);
    match found {
        None => Err(ApiError::not_found(format!(
            "there is no local branch {name}"
        ))),
        Some(one) if one.current => Err(ApiError::refused(
            "you are on this branch. Switch to another one first",
        )),
        Some(_) => Ok(()),
    }
}

async fn loss(ctx: Ctx, params: BranchName) -> Result<BranchLoss, ApiError> {
    with_repo(&ctx, move |_, repo| {
        check_deletable(&repo, &params.name)?;
        let head = repo.git.head_of(&params.name)?;
        let tracked = repo.git.tracked(&params.name);
        Ok(BranchLoss {
            unmerged: !repo.git.is_held(&params.name, &head, None)?,
            unmerged_with_remote: !repo.git.is_held(&params.name, &head, tracked.as_ref())?,
            upstream: tracked.map(|one| one.name()),
        })
    })
    .await
}

#[derive(Deserialize, TS)]
struct DeleteBranch {
    name: String,
    /// Xóa cả nhánh cùng tên trên remote.
    remote: bool,
    /// Tên do nơi gọi đặt, để dừng được bằng `git.stop`.
    job: String,
}

#[derive(Serialize, TS)]
struct DeletedBranch {
    head: String,
    upstream: Option<String>,
}

async fn delete(ctx: Ctx, params: DeleteBranch) -> Result<DeletedBranch, ApiError> {
    with_repo(&ctx, move |ctx, repo| {
        check_deletable(&repo, &params.name)?;
        let head = repo.git.head_of(&params.name)?;
        let tracked = repo.git.tracked(&params.name);
        // Đẩy lên remote có thể hỏng, nên làm trước khi xóa bản ở máy.
        if params.remote {
            let Some(tracked) = &tracked else {
                return Err(ApiError::refused(
                    "this branch has no branch of the same name on a remote",
                ));
            };
            online(ctx, &params.job, |limit| {
                repo.git.delete_remote_branch(tracked, limit)
            })?;
        }
        repo.git.delete_branch(&params.name)?;
        Ok(DeletedBranch {
            head,
            upstream: tracked.as_ref().map(Tracked::name),
        })
    })
    .await
}

#[derive(Deserialize, TS)]
struct RestoreBranch {
    name: String,
    head: String,
    upstream: Option<String>,
    /// Nhánh trên remote cũng đã bị xóa nên phải đẩy lại.
    pushed: bool,
    job: String,
}

async fn restore(ctx: Ctx, params: RestoreBranch) -> Result<(), ApiError> {
    if !params.head.chars().all(|c| c.is_ascii_hexdigit()) || params.head.is_empty() {
        return Err(ApiError::invalid("not a commit"));
    }
    with_repo(&ctx, move |ctx, repo| {
        repo.git.restore_branch(&params.name, &params.head)?;
        let Some(upstream) = &params.upstream else {
            return Ok(());
        };
        if params.pushed {
            let remote = upstream
                .strip_suffix(&params.name)
                .and_then(|rest| rest.strip_suffix('/'))
                .ok_or_else(|| ApiError::invalid("not a branch on a remote"))?;
            online(ctx, &params.job, |limit| {
                repo.git.push_back(remote, &params.name, limit)
            })?;
        }
        Ok(repo.git.follow(&params.name, upstream)?)
    })
    .await
}

/// Một lệnh nói chuyện với remote, dừng được bằng `git.stop`.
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

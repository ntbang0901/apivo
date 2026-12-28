//! Xóa nhánh, và tạo lại đúng chỗ cũ khi người dùng hoàn tác.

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

/// Chỉ xóa được nhánh ở máy, và không phải nhánh đang mở ở đâu đó. Hỏi trước, vì nhánh trên remote
/// bị xóa trước bản ở máy.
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
        // Nhánh trên remote có thể đã đi trước bản ở máy.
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
    /// Xóa cả nhánh cùng tên trên remote.
    remote: bool,
    /// Tên do nơi gọi đặt, để dừng được bằng `git.stop`.
    job: String,
}

/// Đủ để tạo lại đúng như trước.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct DeletedBranch {
    head: String,
    /// Nhánh mà nó đang theo.
    upstream: Option<String>,
    /// Commit ở đầu nhánh trên remote, khi nhánh đó cũng bị xóa.
    remote_head: Option<String>,
}

async fn delete(ctx: Ctx, params: DeleteBranch) -> Result<DeletedBranch, ApiError> {
    with_repo(&ctx, move |ctx, repo| {
        let branch = deletable(&repo, &params.name)?;
        let head = repo.git.head_of(&params.name)?;
        let tracked = repo.git.tracked(&params.name);
        let mut remote_head = None;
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
            remote_head = Some(tracked.head.clone());
        }
        repo.git.delete_branch(&params.name)?;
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
    /// Có thì nhánh trên remote cũng đã bị xóa, phải đẩy lại ở commit này.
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
        // Nhánh được theo có thể đã mất từ lâu. Nhánh vừa tạo lại vẫn là thứ người dùng cần.
        let _ = repo.git.follow(&params.name, upstream);
        Ok(())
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

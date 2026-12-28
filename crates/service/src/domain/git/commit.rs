//! Commit đúng những gì người dùng chọn.

use s1post_git::Limit;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    Repo,
    changes::{self, Item},
    company, with_repo,
};
use crate::{
    ApiError,
    ctx::Ctx,
    route::{Nothing, Route},
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("git.commit", commit),
        Route::new("git.author", author),
        Route::new("git.identity", identity),
    ]
}

#[derive(Deserialize, TS)]
struct CommitChanges {
    message: String,
    keys: Vec<String>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct Committed {
    /// Mã commit rút gọn.
    id: String,
    /// Số mục đã vào commit, kể cả những mục phải đi cùng mục được chọn.
    items: u32,
}

async fn commit(ctx: Ctx, params: CommitChanges) -> Result<Committed, ApiError> {
    let message = params.message.trim().to_owned();
    if message.is_empty() {
        return Err(ApiError::invalid("write a commit message"));
    }
    if params.keys.is_empty() {
        return Err(ApiError::invalid("no changes are selected to commit"));
    }
    with_repo(&ctx, move |ctx, repo| {
        if repo.git.unfinished().is_some() {
            return Err(ApiError::refused(
                "a merge is in progress. Resolve the conflicts, then press Finish",
            ));
        }
        let (mut found, rest) = split(ctx, &repo, &params.keys)?;
        company::join(&mut found, rest);
        let paths: Vec<&str> = found
            .iter()
            .flat_map(|item| item.change.paths.iter().map(String::as_str))
            .collect();
        repo.git.stage(&paths)?;
        repo.git.commit(&message, &paths)?;
        let id = repo.git.run(&["rev-parse", "HEAD"], Limit::default())?;
        Ok(Committed {
            id: String::from_utf8_lossy(&id)
                .chars()
                .take(s1post_git::SHORT)
                .collect(),
            items: u32::try_from(found.len()).unwrap_or(u32::MAX),
        })
    })
    .await
}

/// Một file sẽ vào commit.
pub(crate) struct Committing {
    /// ID phần tử, `None` với file không phải phần tử.
    pub item: Option<String>,
    pub name: String,
    /// Tính từ thư mục workspace.
    pub path: String,
}

/// Những file có nội dung mới sẽ vào commit khi chọn `keys`, kể cả những mục phải đi cùng.
pub(crate) async fn committing(ctx: &Ctx, keys: Vec<String>) -> Result<Vec<Committing>, ApiError> {
    with_repo(ctx, move |ctx, repo| {
        let (mut found, rest) = split(ctx, &repo, &keys)?;
        company::join(&mut found, rest);
        let files = found.into_iter().filter_map(|item| {
            let new = item.new.map(|new| new.path);
            let path = new.or_else(|| item.change.paths.into_iter().next())?;
            Some(Committing {
                item: item.change.item,
                name: item.change.name,
                path,
            })
        });
        Ok(files.collect())
    })
    .await
}

/// Những thay đổi được chọn, và những thay đổi còn lại.
pub(super) fn split(
    ctx: &Ctx,
    repo: &Repo,
    keys: &[String],
) -> Result<(Vec<Item>, Vec<Item>), ApiError> {
    let all = changes::collect(ctx, repo, &repo.git.status()?)?;
    let (chosen, rest): (Vec<Item>, Vec<Item>) = all
        .into_iter()
        .partition(|item| keys.contains(&item.change.key));
    if keys
        .iter()
        .any(|key| chosen.iter().all(|item| item.change.key != *key))
    {
        return Err(ApiError::not_found(
            "some changes are gone; the file may have been edited or committed elsewhere",
        ));
    }
    Ok((chosen, rest))
}

#[derive(Serialize, Deserialize, TS)]
struct GitIdentity {
    name: String,
    email: String,
}

/// Tên và email git đang ghi vào commit ở repo này, trống khi chưa đặt.
async fn author(ctx: Ctx, _: Nothing) -> Result<GitIdentity, ApiError> {
    with_repo(&ctx, |_, repo| {
        let setting = |name| repo.git.setting(name).unwrap_or_default();
        Ok(GitIdentity {
            name: setting("user.name"),
            email: setting("user.email"),
        })
    })
    .await
}

/// Tên và email ghi vào commit, đặt cho riêng repo này.
async fn identity(ctx: Ctx, params: GitIdentity) -> Result<(), ApiError> {
    let (name, email) = (
        params.name.trim().to_owned(),
        params.email.trim().to_owned(),
    );
    if name.is_empty() || !email.contains('@') {
        return Err(ApiError::invalid(
            "a name and an email address are both required",
        ));
    }
    with_repo(&ctx, move |_, repo| {
        repo.git.set_setting("user.name", &name)?;
        repo.git.set_setting("user.email", &email)?;
        Ok(())
    })
    .await
}

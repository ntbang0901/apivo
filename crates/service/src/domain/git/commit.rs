//! Commit đúng những gì người dùng chọn, và bỏ thay đổi.

use std::fs;

use s1post_git::Limit;
use s1post_store::Kind;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    Repo,
    changes::{self, ChangeAction, Item},
    with_repo,
};
use crate::{ApiError, ctx::Ctx, domain::trash, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("git.commit", commit),
        Route::new("git.discard", discard),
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
    files: u32,
}

async fn commit(ctx: Ctx, params: CommitChanges) -> Result<Committed, ApiError> {
    let message = params.message.trim().to_owned();
    if message.is_empty() {
        return Err(ApiError::invalid("hãy viết lời nhắn cho commit"));
    }
    if params.keys.is_empty() {
        return Err(ApiError::invalid("chưa chọn thay đổi nào để commit"));
    }
    with_repo(&ctx, move |ctx, repo| {
        if repo.git.unfinished().is_some() {
            return Err(ApiError::refused(
                "đang ghép dở. Hãy giải quyết xung đột rồi bấm Hoàn tất",
            ));
        }
        let found = changes::find(ctx, &repo, &params.keys)?;
        let paths: Vec<String> = found
            .iter()
            .flat_map(|item| item.change.paths.clone())
            .collect();
        let (there, gone): (Vec<&String>, Vec<&String>) =
            paths.iter().partition(|path| repo.root.join(path).exists());
        run(&repo, &["add", "-A", "--"], &there)?;
        run(
            &repo,
            &["rm", "--cached", "-q", "--ignore-unmatch", "--"],
            &gone,
        )?;
        // Kèm đường dẫn thì những file khác đã stage sẵn vẫn nằm yên ở đó.
        let all: Vec<&String> = paths.iter().collect();
        run(&repo, &["commit", "-q", "-m", &message, "--"], &all)?;
        let id = repo.git.run(&["rev-parse", "HEAD"], Limit::default())?;
        Ok(Committed {
            id: String::from_utf8_lossy(&id)
                .chars()
                .take(s1post_git::SHORT)
                .collect(),
            files: u32::try_from(paths.len()).unwrap_or(u32::MAX),
        })
    })
    .await
}

/// Dài quá thì hệ điều hành không nhận, nên chia thành nhiều lượt.
const PER_CALL: usize = 500;

/// Chạy lệnh với danh sách đường dẫn ở cuối. Danh sách trống thì không chạy, vì git sẽ hiểu là tất cả.
fn run(repo: &Repo, args: &[&str], paths: &[&String]) -> Result<(), ApiError> {
    // Commit phải nhận đủ mọi đường dẫn trong một lần.
    let size = if args[0] == "commit" {
        paths.len()
    } else {
        PER_CALL
    };
    for some in paths.chunks(size.max(1)) {
        let mut all = args.to_vec();
        all.extend(some.iter().map(|path| path.as_str()));
        repo.git.run(&all, Limit::default())?;
    }
    Ok(())
}

#[derive(Deserialize, TS)]
struct DiscardChanges {
    keys: Vec<String>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct DiscardedChanges {
    /// Số bản đã vào thùng rác.
    trashed: u32,
}

/// Đưa các phần tử về như ở commit cuối. Bản đang sửa vào thùng rác trước.
async fn discard(ctx: Ctx, params: DiscardChanges) -> Result<DiscardedChanges, ApiError> {
    with_repo(&ctx, move |ctx, repo| {
        let mut found = changes::find(ctx, &repo, &params.keys)?;
        for item in &found {
            check(item)?;
        }
        // Đưa file về chỗ cũ trước rồi mới bỏ thứ mới thêm, để thư mục mới không kéo theo file vừa
        // được chuyển vào đó.
        found.sort_by_key(|item| item.change.action == ChangeAction::Added);
        let mut trashed = 0;
        for item in found {
            trashed += u32::from(undo(ctx, &repo, &item)?);
        }
        ctx.space()?.edit(&ctx.app, |files| files.reload())?;
        Ok(DiscardedChanges { trashed })
    })
    .await
}

fn check(item: &Item) -> Result<(), ApiError> {
    let name = &item.change.name;
    if item.change.item.is_none() {
        return Err(ApiError::refused(format!(
            "“{name}” không phải phần tử của workspace nên app không bỏ thay đổi của nó"
        )));
    }
    if item.change.broken {
        return Err(ApiError::refused(format!(
            "“{name}” đang lỗi nên không giữ được bản hiện tại trong thùng rác. Hãy sửa nó trước"
        )));
    }
    Ok(())
}

/// `true` khi bản đang sửa đã vào thùng rác.
fn undo(ctx: &Ctx, repo: &Repo, item: &Item) -> Result<bool, ApiError> {
    let trashed = keep_copy(ctx, item)?;
    if let Some(new) = &item.new
        && item.old.as_ref().is_none_or(|old| old.path != new.path)
    {
        run(
            repo,
            &["rm", "--cached", "-q", "-r", "--ignore-unmatch", "--"],
            &[&new.path],
        )?;
        // Phần tử mới thêm đã rời đi cùng lúc vào thùng rác.
        let _ = fs::remove_file(repo.root.join(&new.path));
    }
    if let Some(old) = &item.old {
        run(
            repo,
            &["restore", "--source=HEAD", "--staged", "--worktree", "--"],
            &[&old.path],
        )?;
    }
    Ok(trashed)
}

/// Bản đang sửa thành một mục trong thùng rác. Thứ mới thêm thì chính nó đi vào đó.
fn keep_copy(ctx: &Ctx, item: &Item) -> Result<bool, ApiError> {
    let Some(id) = item.change.item.clone() else {
        return Ok(false);
    };
    let is_group = matches!(item.change.kind, Some(Kind::Collection | Kind::Folder));
    let is_new = item.old.is_none();
    // Sửa tên hay cài đặt của collection thì lịch sử thay đổi giữ bản hiện tại, chép cả cây là thừa.
    let is_worth = is_new || (!is_group && !item.change.parts.is_empty());
    if item.new.is_none() || !is_worth {
        return Ok(false);
    }
    let folder = trash::folder(ctx)?;
    let name = format!("{} (bản đã bỏ)", item.change.name);
    let (thrown, failure) = ctx.space()?.edit(&ctx.app, |files| {
        files.reload()?;
        if files.get(&id).is_err() || id == s1post_store::GLOBALS {
            return Ok((vec![], None));
        }
        let gone = match is_new {
            true => id.clone(),
            false => files.duplicate(&id, &name)?,
        };
        Ok(trash::throw(files, &[gone], &folder))
    })?;
    trash::remember(ctx, &thrown)?;
    match failure {
        Some(error) => Err(error.into()),
        None => Ok(!thrown.is_empty()),
    }
}

#[derive(Deserialize, TS)]
struct GitIdentity {
    name: String,
    email: String,
}

/// Tên và email ghi vào commit, đặt cho riêng repo này.
async fn identity(ctx: Ctx, params: GitIdentity) -> Result<(), ApiError> {
    let (name, email) = (
        params.name.trim().to_owned(),
        params.email.trim().to_owned(),
    );
    if name.is_empty() || !email.contains('@') {
        return Err(ApiError::invalid("cần cả tên và một địa chỉ email"));
    }
    with_repo(&ctx, move |_, repo| {
        repo.git.set_setting("user.name", &name)?;
        repo.git.set_setting("user.email", &email)?;
        Ok(())
    })
    .await
}

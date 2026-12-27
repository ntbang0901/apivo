//! Xóa workspace: thư mục vào thùng rác của hệ điều hành, dữ liệu trên máy này bị xóa hẳn.

use s1post_git::Git;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use s1post_local::LocalData;
use s1post_scan::IGNORE_FILE;
use s1post_store::Workspace;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    entry::{real, require},
    git,
    known::{WorkspaceId, row},
    place::precious,
    scratch,
};
use crate::{ApiError, AppEvent, ctx::Ctx, domain::trash};

/// Những file thường đi kèm một workspace đứng riêng, không phải là việc khác của người dùng.
const COMPANIONS: [&str; 4] = [".gitattributes", ".gitignore", "LICENSE", "README.md"];
/// `.git` được nói tới riêng, còn file kia do Finder tự tạo.
const HIDDEN: [&str; 2] = [".git", ".DS_Store"];
#[cfg(target_os = "macos")]
const TRASH: (&str, &[&str]) = ("/usr/bin/trash", &["-s"]);
#[cfg(not(target_os = "macos"))]
const TRASH: (&str, &[&str]) = ("/usr/bin/gio", &["trash"]);

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RemovalPlan {
    path: String,
    /// Những thứ ở gốc do app tạo ra.
    entries: Vec<String>,
    /// File kèm theo, chỉ đi cùng khi xóa cả thư mục.
    companions: Vec<String>,
    /// Những thứ khác ở gốc. Có thì mặc định phải giữ lại.
    others: Vec<String>,
    /// Vì sao không được xóa cả thư mục, chỉ được xóa `entries`.
    only_entries: Option<String>,
    /// Chính thư mục này là một repo Git, nên lịch sử commit cũng đi theo nó.
    has_history: bool,
    /// Số file chưa commit.
    changes: Option<u32>,
    data: LocalData,
    /// Máy này có thùng rác mà app dùng được.
    can_trash: bool,
}

pub(super) async fn removal(ctx: Ctx, params: WorkspaceId) -> Result<RemovalPlan, ApiError> {
    let row = row(&ctx, &params.id)?;
    scratch::refuse(&ctx, &row.path)?;
    let root = PathBuf::from(&row.path);
    require(&root, &row.manifest)?;
    let own = names(&own_paths(&root));
    let mut rest: Vec<String> = fs::read_dir(&root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !own.contains(name) && !HIDDEN.contains(&name.as_str()))
        .collect();
    rest.sort();
    let (companions, others): (Vec<_>, Vec<_>) = rest
        .into_iter()
        .partition(|name| COMPANIONS.contains(&name.as_str()));
    let repo = Git::repo_of(&root);
    let only_entries = match precious(&ctx, &root)? {
        Some(reason) => Some(reason),
        None if repo.is_some() && !others.is_empty() => {
            Some("thư mục này nằm trong một repo Git có file khác".into())
        }
        None => None,
    };
    let asked = root.clone();
    let changes = tokio::task::spawn_blocking(move || git::changes(&asked)).await?;
    Ok(RemovalPlan {
        path: row.path,
        entries: own,
        companions,
        others,
        only_entries,
        has_history: repo.is_some_and(|repo| repo == root),
        changes,
        data: ctx.db().local_data(&row.id)?,
        can_trash: ctx.app.trash().is_some() || Path::new(TRASH.0).exists(),
    })
}

/// Kèm danh sách bỏ qua của phần quét bí mật, thứ mà `store` không biết tới.
fn own_paths(root: &Path) -> Vec<PathBuf> {
    let mut own = Workspace::own_paths(root);
    own.extend(Some(root.join(IGNORE_FILE)).filter(|path| path.exists()));
    own
}

fn names(paths: &[PathBuf]) -> Vec<String> {
    let names = paths.iter().filter_map(|path| path.file_name());
    names
        .map(|name| name.to_string_lossy().into_owned())
        .collect()
}

#[derive(Deserialize, TS)]
pub(crate) struct RemoveWorkspace {
    id: String,
    /// Xóa cả thư mục, hay chỉ những thứ do app tạo ra.
    whole: bool,
}

pub(super) async fn remove(ctx: Ctx, params: RemoveWorkspace) -> Result<(), ApiError> {
    // Xem lại lần nữa, vì thư mục có thể đã khác lúc người dùng đọc lời hỏi.
    let id = WorkspaceId {
        id: params.id.clone(),
    };
    let plan = removal(ctx.clone(), id).await?;
    if let Some(reason) = plan.only_entries.filter(|_| params.whole) {
        return Err(ApiError::refused(format!(
            "không xóa cả thư mục được: {reason}"
        )));
    }
    let root = PathBuf::from(&plan.path);
    let targets = if params.whole {
        vec![real(&root)]
    } else {
        own_paths(&root)
    };
    let space = ctx.app.space(&params.id);
    let trash = ctx.app.trash().cloned();
    tokio::task::spawn_blocking(move || {
        let work = || throw_away(&targets, trash.as_deref());
        space.map_or_else(work, |space| space.hold(work))
    })
    .await??;
    // Thư mục đã nằm yên trong thùng rác rồi mới xóa phần trên máy, vì phần này không lấy lại được.
    ctx.app.close_space(&params.id);
    ctx.db().erase_workspace(&params.id)?;
    let _ = fs::remove_dir_all(ctx.app.data_dir().join("trash").join(&params.id));
    ctx.app.emit(Some(params.id), AppEvent::WorkspaceRemoved);
    ctx.app.emit(None, AppEvent::WorkspacesChanged);
    trash::announce(&ctx.app);
    Ok(())
}

fn throw_away(paths: &[PathBuf], trash: Option<&Path>) -> Result<(), ApiError> {
    let failed =
        |why: String| ApiError::refused(format!("không đưa được vào thùng rác của máy: {why}"));
    if let Some(trash) = trash {
        let bin = trash.join(s1post_store::new_id());
        fs::create_dir_all(&bin).map_err(|error| failed(error.to_string()))?;
        return paths.iter().try_for_each(|path| {
            let name = path.file_name().unwrap_or_default();
            fs::rename(path, bin.join(name)).map_err(|error| failed(error.to_string()))
        });
    }
    let (program, options) = TRASH;
    let done = Command::new(program)
        .args(options)
        .args(paths)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| failed(error.to_string()))?;
    // Lệnh báo xong mà file còn đó thì không được coi là đã xóa.
    match paths.iter().find(|path| path.exists()) {
        None if done.status.success() => Ok(()),
        _ => {
            let why = String::from_utf8_lossy(&done.stderr);
            Err(failed(why.trim().to_owned()))
        }
    }
}

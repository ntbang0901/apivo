//! Những workspace máy này đã biết.

use s1post_git::Git;
use std::{fs, path::Path, path::PathBuf, time::Duration};

use s1post_local::WorkspaceRow;
use s1post_store::Workspace;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{entry, git, look::Look, read, scratch};
use crate::{ApiError, AppEvent, ctx::Ctx, route::Nothing};

/// Ổ mạng ngủ quên không được làm cả danh sách phải chờ.
const PATIENCE: Duration = Duration::from_millis(700);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum Presence {
    Ready,
    /// Thư mục đã bị dời đi, đổi tên hoặc xóa.
    Missing,
    /// Thư mục còn đó nhưng không đọc được `s1post.yaml`.
    Broken,
    /// Ổ đĩa chưa trả lời kịp nên chưa biết.
    Slow,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KnownWorkspace {
    id: String,
    path: String,
    name: String,
    opened_at: i64,
    starred: bool,
    archived_at: Option<i64>,
    presence: Presence,
    /// Vì sao không đọc được `s1post.yaml`.
    problem: Option<String>,
    /// Nhánh Git đang đứng, hoặc mã commit rút gọn khi không đứng ở nhánh nào.
    branch: Option<String>,
    look: Option<Look>,
}

impl KnownWorkspace {
    fn from_row(row: &WorkspaceRow, presence: Presence) -> Self {
        Self {
            id: row.id.clone(),
            path: row.path.clone(),
            name: row.name.clone(),
            opened_at: row.opened_at,
            starred: row.starred,
            archived_at: row.archived_at,
            presence,
            problem: None,
            branch: None,
            look: row.look.as_ref().and_then(Look::read),
        }
    }

    fn look_at(row: &WorkspaceRow) -> Self {
        let root = Path::new(&row.path);
        let mut known = match entry::manifest_at(root, &row.manifest) {
            Ok(None) => return Self::from_row(row, Presence::Missing),
            Err(problem) => Self {
                problem: Some(problem.to_string()),
                ..Self::from_row(row, Presence::Broken)
            },
            Ok(Some(manifest)) => {
                let mut known = Self::from_row(row, Presence::Ready);
                known.look = known.look.or_else(|| Look::shared(&manifest));
                if !manifest.name.trim().is_empty() {
                    known.name = manifest.name;
                }
                known
            }
        };
        known.branch = Git::branch_of(root);
        known
    }
}

/// Mới mở đứng trước, kể cả những cái đã lưu trữ.
pub(super) async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<KnownWorkspace>, ApiError> {
    let looks: Vec<_> = ctx
        .db()
        .workspaces()?
        .into_iter()
        .filter(|row| row.listed && !scratch::holds(&ctx, Path::new(&row.path)))
        .map(|row| {
            let copy = row.clone();
            let look = tokio::task::spawn_blocking(move || KnownWorkspace::look_at(&copy));
            (row, look)
        })
        .collect();
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut known = vec![];
    for (row, look) in looks {
        known.push(match tokio::time::timeout_at(deadline, look).await {
            Ok(found) => found?,
            Err(_) => KnownWorkspace::from_row(&row, Presence::Slow),
        });
    }
    Ok(known)
}

pub(super) fn row(ctx: &Ctx, id: &str) -> Result<WorkspaceRow, ApiError> {
    ctx.db()
        .workspace(id)?
        .ok_or_else(|| ApiError::not_found("this workspace is no longer in the list"))
}

#[derive(Deserialize, TS)]
pub(crate) struct WorkspaceId {
    pub id: String,
}

#[derive(Debug, Serialize, TS)]
pub(crate) struct WorkspaceDetails {
    collections: u32,
    environments: u32,
    requests: u32,
    /// Số file chưa commit. `null` khi không nằm trong Git hoặc không hỏi được Git.
    changes: Option<u32>,
    /// Số byte của những file do app tạo ra.
    size: u64,
}

pub(super) async fn details(ctx: Ctx, params: WorkspaceId) -> Result<WorkspaceDetails, ApiError> {
    let root = PathBuf::from(row(&ctx, &params.id)?.path);
    let files = read(root.clone()).await?;
    let found = tokio::task::spawn_blocking(move || WorkspaceDetails {
        collections: count(files.collections().len()),
        environments: count(files.environments().len()),
        requests: files
            .collections()
            .iter()
            .map(|id| requests(&files, id))
            .sum(),
        changes: git::changes(&root),
        size: Workspace::own_paths(&root)
            .iter()
            .map(|path| size(path))
            .sum(),
    });
    Ok(found.await?)
}

pub(super) fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

pub(super) fn requests(files: &Workspace, id: &str) -> u32 {
    let Ok(entry) = files.get(id) else { return 0 };
    let inside: u32 = entry.children.iter().map(|id| requests(files, id)).sum();
    inside + u32::from(entry.kind.is_item())
}

fn size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if !meta.is_dir() {
        return meta.len();
    }
    let entries = fs::read_dir(path).into_iter().flatten().flatten();
    entries.map(|entry| size(&entry.path())).sum()
}

#[derive(Deserialize, TS)]
pub(crate) struct StarWorkspace {
    id: String,
    starred: bool,
}

pub(super) async fn star(ctx: Ctx, params: StarWorkspace) -> Result<(), ApiError> {
    ctx.db().star_workspace(&params.id, params.starred)?;
    ctx.app.emit(None, AppEvent::WorkspacesChanged);
    Ok(())
}

#[derive(Deserialize, TS)]
pub(crate) struct ArchiveWorkspace {
    id: String,
    archived: bool,
}

pub(super) async fn archive(ctx: Ctx, params: ArchiveWorkspace) -> Result<(), ApiError> {
    ctx.db().archive_workspace(&params.id, params.archived)?;
    ctx.app.emit(None, AppEvent::WorkspacesChanged);
    Ok(())
}

#[derive(Deserialize, TS)]
pub(crate) struct ForgetWorkspace {
    id: String,
    /// `false` là đưa lại vào danh sách.
    forgotten: bool,
}

pub(super) async fn forget(ctx: Ctx, params: ForgetWorkspace) -> Result<(), ApiError> {
    ctx.db().list_workspace(&params.id, !params.forgotten)?;
    ctx.app.emit(None, AppEvent::WorkspacesChanged);
    Ok(())
}

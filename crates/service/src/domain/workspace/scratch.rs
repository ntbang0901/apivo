//! Khu nháp: một workspace nằm trong thư mục dữ liệu của app, để thử ngay khi chưa chọn thư mục nào.
//! Nó là workspace như mọi cái khác, chỉ không nằm trong danh sách và không đổi tên, chuyển hay xóa.

use std::path::{Path, PathBuf};

use s1post_local::WorkspaceRow;
use s1post_store::{Doc, Workspace, new_id};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::{OpenWorkspace, WorkspaceInfo, entry, known, open, read};
use crate::{ApiError, ctx::Ctx, route::Nothing};

/// Tên ghi trong file. Giao diện hiện tên theo ngôn ngữ đang chọn.
const NAME: &str = "Khu nháp";
const FOLDER: &str = "scratch";

fn folder(ctx: &Ctx) -> PathBuf {
    ctx.app.data_dir().join(FOLDER)
}

/// Hỏi đĩa đường dẫn thật có thể rất lâu với ổ mạng, nên chỉ hỏi khi chữ trong đường dẫn còn gợi ra
/// khu nháp.
pub(crate) fn holds(ctx: &Ctx, path: &Path) -> bool {
    let folder = folder(ctx);
    let named = path.components().any(|part| part.as_os_str() == FOLDER);
    path.starts_with(&folder) || named && entry::real(path).starts_with(entry::real(&folder))
}

pub(super) fn refuse(ctx: &Ctx, path: &str) -> Result<(), ApiError> {
    if holds(ctx, Path::new(path)) {
        return Err(ApiError::refused(
            "đây là khu nháp nên không làm được việc này. Hãy tạo workspace từ khu nháp trước",
        ));
    }
    Ok(())
}

/// Khu nháp đang dùng, `None` khi chưa ai cần tới nó. File của nó hỏng thì nó vẫn là khu nháp đang
/// dùng: mở ra sẽ báo lỗi, chứ tạo cái mới thì mọi thứ bên trong biến mất không lời giải thích.
pub(super) fn current(ctx: &Ctx) -> Result<Option<WorkspaceRow>, ApiError> {
    let rows = ctx.db().workspaces()?;
    Ok(rows.into_iter().find(|row| {
        let path = Path::new(&row.path);
        holds(ctx, path) && !entry::is_gone(path, &row.manifest)
    }))
}

/// Mở khu nháp, tạo nó ở lần đầu cần tới.
pub(super) async fn enter(ctx: Ctx, _: Nothing) -> Result<WorkspaceInfo, ApiError> {
    let _alone = ctx.app.scratch().lock().await;
    if let Some(row) = current(&ctx)? {
        return open(ctx.clone(), OpenWorkspace { path: row.path }).await;
    }
    let root = folder(&ctx).join(new_id());
    let files = tokio::task::spawn_blocking(move || Workspace::create(root, NAME)).await??;
    entry::enter(&ctx, files)
}

/// Những gì sẽ đi theo nếu tạo workspace từ khu nháp.
#[derive(Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct ScratchContents {
    /// `null` khi chưa có khu nháp.
    path: Option<String>,
    collections: u32,
    mocks: u32,
    /// Gồm cả những request chưa lưu đã có gì đó bên trong.
    requests: u32,
    environments: u32,
    datasets: u32,
    header_presets: u32,
    sends: u32,
    /// Request chưa lưu và chữ sửa dở.
    drafts: u32,
    /// Có thứ người dùng tự tạo ra, đáng để giữ.
    something: bool,
}

pub(super) async fn contents(ctx: Ctx, _: Nothing) -> Result<ScratchContents, ApiError> {
    let Some(row) = current(&ctx)? else {
        return Ok(ScratchContents::default());
    };
    let files = read(PathBuf::from(&row.path)).await?;
    let drafts = ctx.db().drafts(&row.id)?;
    let unsaved = drafts
        .values()
        .filter(|draft| is_unsaved_work(draft))
        .count();
    let saved: u32 = files
        .collections()
        .iter()
        .map(|id| known::requests(&files, id))
        .sum();
    let mut found = ScratchContents {
        path: Some(row.path),
        collections: known::count(files.collections().len()),
        mocks: known::count(files.mocks().len()),
        requests: saved + known::count(unsaved),
        environments: known::count(files.environments().len()),
        datasets: known::count(files.datasets().len()),
        header_presets: known::count(files.manifest().header_presets.len()),
        sends: known::count(ctx.db().history_ids(&row.id)?.len()),
        drafts: known::count(drafts.len()),
        something: false,
    };
    let globals = crate::values::Layer::globals(&files);
    let items = found.collections
        + found.mocks
        + found.requests
        + found.environments
        + found.datasets
        + found.header_presets;
    found.something = items + found.sends > 0 || !globals.variables.is_empty();
    Ok(found)
}

/// Nháp chưa có chỗ trong cây mà người dùng đã gõ gì đó, không kể tên. Bản chỉ mở lại từ lịch sử thì
/// vẫn còn trong lịch sử.
fn is_unsaved_work(draft: &Value) -> bool {
    if !draft["saved"].is_null() || draft["copied"] == true {
        return false;
    }
    let read = |doc: &Value| serde_json::from_value::<Doc>(doc.clone());
    let Ok(doc) = read(&draft["doc"]) else {
        return true;
    };
    let blank = read(&draft["blank"]);
    let mut blank = blank.unwrap_or_else(|_| Doc::Request(Box::default()));
    blank.set_name(doc.name());
    doc != blank
}

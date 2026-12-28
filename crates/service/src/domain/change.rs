//! Lịch sử thay đổi của một phần tử, một collection hay cả workspace: từ các bản app tự giữ trên
//! máy, và từ Git khi workspace nằm trong repo.

pub(crate) mod record;
mod restore;
mod sources;

use s1post_local::ChangeKind;
use s1post_store::{Kind, PartChange, diff};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    domain::compare,
    route::{Nothing, Route},
};
use sources::{History, Point};

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = vec![
        Route::new("change.list", list),
        Route::new("change.show", show),
        Route::new("change.activity", activity),
    ];
    routes.extend(restore::routes());
    routes
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum HistoryAction {
    /// Bản có sẵn từ trước lần thay đổi đầu tiên mà app thấy.
    Baseline,
    Created,
    Edited,
    Moved,
    Removed,
    Restored,
    Imported,
    Synced,
}

impl From<ChangeKind> for HistoryAction {
    fn from(kind: ChangeKind) -> Self {
        match kind {
            ChangeKind::Baseline => Self::Baseline,
            ChangeKind::Created => Self::Created,
            ChangeKind::Edited => Self::Edited,
            ChangeKind::Moved => Self::Moved,
            ChangeKind::Removed => Self::Removed,
            ChangeKind::Restored => Self::Restored,
            ChangeKind::Imported => Self::Imported,
            ChangeKind::Synced => Self::Synced,
        }
    }
}

#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct VersionItem {
    item: String,
    name: String,
    kind: Option<Kind>,
    action: HistoryAction,
    /// Khác gì so với bản ngay trước.
    parts: Vec<PartChange>,
}

/// Một lần lưu của app, hoặc một commit.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct VersionView {
    /// Để mở hay đưa về bản này: `local:<số>` hoặc `git:<mã commit>`.
    reference: String,
    /// Mili giây từ 1970.
    #[ts(type = "number")]
    at: i64,
    /// Người commit. `null` là thay đổi trên máy này.
    author: Option<String>,
    /// Lời nhắn của commit.
    title: Option<String>,
    items: Vec<VersionItem>,
}

/// Số bản nhiều nhất đem hiện ra cùng lúc.
const MOST: usize = 200;

#[derive(Deserialize, TS)]
struct ItemHistory {
    id: String,
}

/// Lịch sử của một phần tử; với collection và folder là của mọi thứ bên trong. Mới nhất đứng đầu.
async fn list(ctx: Ctx, params: ItemHistory) -> Result<Vec<VersionView>, ApiError> {
    ctx.blocking(move |ctx| {
        let history = History::read(ctx)?;
        let mut found = history.local(Some(&params.id))?;
        found.extend(history.git(Some(&params.id))?);
        found.sort_by_key(|version| std::cmp::Reverse(version.at));
        Ok(found)
    })
    .await
}

/// Dòng thời gian của cả workspace, mới nhất đứng đầu.
async fn activity(ctx: Ctx, _: Nothing) -> Result<Vec<VersionView>, ApiError> {
    ctx.blocking(|ctx| {
        let history = History::read(ctx)?;
        let mut found = history.local(None)?;
        found.extend(history.git(None)?);
        found.sort_by_key(|version| std::cmp::Reverse(version.at));
        found.truncate(MOST);
        Ok(found)
    })
    .await
}

#[derive(Deserialize, TS)]
struct ShowVersion {
    item: String,
    reference: String,
    /// Hiện cả giá trị bí mật gõ thẳng vào request.
    reveal: bool,
}

/// Một bản của phần tử, cạnh bản ngay trước nó và bản đang có.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ShownVersion {
    /// Dạng YAML. `null` khi lúc đó chưa có, hoặc đã bị xóa.
    before: Option<String>,
    after: Option<String>,
    current: Option<String>,
    /// Khác gì giữa bản này và bản đang có.
    since: Vec<PartChange>,
    hidden: bool,
}

async fn show(ctx: Ctx, params: ShowVersion) -> Result<ShownVersion, ApiError> {
    ctx.blocking(move |ctx| {
        let history = History::read(ctx)?;
        let version = history.version(&params.item, &Point::parse(&params.reference)?)?;
        let current = history.current(&params.item);
        let since = match (version.kept(), &current) {
            (Some(kept), Some(current)) => diff(&kept.doc, current),
            _ => vec![],
        };
        let mut hidden = false;
        let mut text = |doc: Option<&s1post_store::Doc>| -> Result<Option<String>, ApiError> {
            let Some(doc) = doc else { return Ok(None) };
            let (text, covered) = compare::shown(doc, params.reveal)?;
            hidden |= covered;
            Ok(Some(text))
        };
        Ok(ShownVersion {
            before: text(version.before.as_ref().map(|parsed| &parsed.doc))?,
            after: text(version.after.as_ref().map(|parsed| &parsed.doc))?,
            current: text(current.as_ref())?,
            since,
            hidden,
        })
    })
    .await
}

//! Trạng thái đồng bộ của một workspace, như giao diện đọc.

use std::{
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use s1post_git::Git;
use s1post_local::SyncLink;
use serde::{Deserialize, Serialize};
use tokio::{runtime::Handle, time::sleep};
use ts_rs::TS;

use super::session::{Session, Status, lock};
use crate::{ApiError, App, AppEvent, space::Space};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// Workspace chưa nối với server nào.
    #[default]
    Off,
    Idle,
    Working,
    Offline,
    SignedOut,
    Paused,
    /// Dừng lại chờ người dùng, xem `why`.
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum StopReason {
    /// Nhiều phần tử biến mất mà không phải do app xóa.
    Removals,
    /// Workspace không còn trên server, hoặc không còn được thấy.
    Gone,
    Failed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SyncMode {
    /// Gửi khi yên 1,5 giây, nhận khi server báo.
    #[default]
    Auto,
    /// Chỉ khi người dùng bấm.
    Manual,
}

/// Một phần tử đã biến mất khỏi máy, đang chờ người dùng trả lời.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Removal {
    pub id: String,
    /// Loại phần tử trong cây, hoặc `monitor`, `file`.
    pub kind: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct ServerRef {
    pub id: String,
    pub name: String,
    pub address: String,
}

/// Workspace đang ở nhánh Git khác lần đồng bộ trước.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct BranchNote {
    pub current: String,
    pub previous: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LinkState {
    pub mode: SyncMode,
    pub phase: Phase,
    pub why: Option<StopReason>,
    /// Câu nói vì sao đang dừng hay mất mạng.
    pub message: Option<String>,
    /// Số thay đổi server chưa nhận.
    pub pending: u32,
    /// Số chỗ đụng nhau đang chờ chọn.
    pub questions: u32,
    /// Số thứ đang chờ: file hỏng, cần app mới hơn, không được sửa.
    pub held: u32,
    #[ts(type = "number | null")]
    pub synced_at: Option<i64>,
    pub server: Option<ServerRef>,
    /// Tên đăng nhập đang dùng với server đó.
    pub account: Option<String>,
    pub removals: Vec<Removal>,
    pub branch: Option<BranchNote>,
    /// ID những phần tử đang có câu hỏi.
    pub asking: Vec<String>,
    /// Workspace nằm trong một repo Git.
    pub git: bool,
}

/// `None` là chưa nối.
pub(crate) fn of(
    app: &App,
    space: &Space,
    link: Option<SyncLink>,
    status: Status,
) -> Result<LinkState, ApiError> {
    let git = Git::repo_of(&space.root).is_some();
    let Some(link) = link else {
        return Ok(LinkState {
            git,
            ..LinkState::default()
        });
    };
    let row = app
        .db()
        .remotes()?
        .into_iter()
        .find(|row| row.id == link.remote);
    let sessions = app.db().sessions(crate::domain::remote::CLIENT)?;
    let account = sessions.into_iter().find(|one| one.remote == link.remote);
    let phase = if link.paused {
        Phase::Paused
    } else if status.signed_out || account.is_none() {
        Phase::SignedOut
    } else if status.stopped.is_some() {
        Phase::Stopped
    } else if status.offline {
        // Đang thử lại ngầm vẫn là mất mạng, tới khi server trả lời.
        Phase::Offline
    } else if status.working {
        Phase::Working
    } else {
        Phase::Idle
    };
    let branch = match (Git::branch_of(&space.root), link.branch) {
        (Some(current), Some(previous)) if current != previous => {
            Some(BranchNote { current, previous })
        }
        _ => None,
    };
    Ok(LinkState {
        mode: if link.mode == "manual" {
            SyncMode::Manual
        } else {
            SyncMode::Auto
        },
        phase,
        why: status.stopped,
        message: status.message,
        pending: status.pending,
        questions: status.questions,
        held: status
            .held
            .saturating_add(u32::try_from(status.broken.len()).unwrap_or(u32::MAX)),
        synced_at: link.synced_at,
        server: row.map(|row| ServerRef {
            id: row.id,
            name: row.name,
            address: row.address,
        }),
        account: account.map(|one| one.login),
        removals: status.removals,
        branch,
        asking: status.asking,
        git,
    })
}

/// Đổi liền nhau trong khoảng này thì chỉ báo một lần, bằng trạng thái lúc hết khoảng.
const GATHER: Duration = Duration::from_millis(200);

/// Sắp báo cho các cửa sổ. Lượt đồng bộ xong trong [`GATHER`] thì thanh dưới không chớp chữ "đang
/// đồng bộ".
pub(crate) fn publish(app: &App, session: &Arc<Session>) {
    if session.telling.swap(true, Ordering::AcqRel) {
        return;
    }
    let Ok(runtime) = Handle::try_current() else {
        session.telling.store(false, Ordering::Release);
        return tell(app, session);
    };
    let (weak, session) = (app.downgrade(), session.clone());
    runtime.spawn(async move {
        sleep(GATHER).await;
        // Hạ cờ trước khi đọc: thay đổi tới sau lúc đọc phải xếp được lượt báo mới.
        session.telling.store(false, Ordering::Release);
        if let Some(app) = weak.upgrade() {
            tell(&app, &session);
        }
    });
}

/// Báo khi có gì khác lần báo trước.
fn tell(app: &App, session: &Session) {
    let Some(space) = app.space(&session.workspace) else {
        return;
    };
    let found = app
        .db()
        .sync_link(&session.workspace)
        .map_err(ApiError::from);
    let Ok(state) = found.and_then(|link| of(app, &space, link, session.status())) else {
        return;
    };
    let mut told = lock(&session.told);
    if told.as_ref() != Some(&state) {
        *told = Some(state.clone());
        app.emit(
            Some(session.workspace.clone()),
            AppEvent::SyncChanged { state },
        );
    }
}

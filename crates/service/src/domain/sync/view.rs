//! Xem trạng thái đồng bộ và điều khiển nó.

use std::sync::Arc;

use s1post_sync::{Reason, Refusal};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    round,
    session::{Session, not_connected},
    state::{LinkState, StopReason, of, publish},
};
use crate::{
    ApiError,
    ctx::Ctx,
    route::{Nothing, Route},
    space::Space,
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("sync.state", state),
        Route::new("sync.now", now),
        Route::new("sync.pause", pause),
        Route::new("sync.resume", resume),
        Route::new("sync.setMode", set_mode),
        Route::new("sync.disconnect", disconnect),
        Route::new("sync.held", held),
        Route::new("sync.log", log),
        Route::new("sync.allowRemoval", allow_removal),
    ]
}

/// Workspace đang mở cùng phiên đồng bộ của nó.
pub(super) fn linked(ctx: &Ctx) -> Result<(Arc<Space>, Arc<Session>), ApiError> {
    let space = ctx.space()?.clone();
    if ctx.db().sync_link(&space.id)?.is_none() {
        return Err(not_connected());
    }
    let session = ctx.app.sync().session(&ctx.app, &space.id);
    Ok((space, session))
}

pub(super) fn current(ctx: &Ctx) -> Result<LinkState, ApiError> {
    let space = ctx.space()?.clone();
    let link = ctx.db().sync_link(&space.id)?;
    let status = match &link {
        Some(_) => ctx.app.sync().session(&ctx.app, &space.id).status(),
        None => Default::default(),
    };
    of(&ctx.app, &space, link, status)
}

async fn state(ctx: Ctx, _: Nothing) -> Result<LinkState, ApiError> {
    current(&ctx)
}

/// Chạy một lượt ngay, kể cả ở chế độ bấm tay, rồi trả trạng thái sau lượt đó.
pub(super) async fn run_now(ctx: &Ctx) -> Result<LinkState, ApiError> {
    let (space, session) = linked(ctx)?;
    session.recheck_removals(&ctx.app, &space).await?;
    session.with_open(|engine| {
        if session.status().stopped != Some(StopReason::Removals) {
            engine.resume();
        }
    });
    session.set_status(|status| {
        status.signed_out = false;
        status.offline = false;
        if status.stopped != Some(StopReason::Removals) {
            status.stopped = None;
        }
        status.working = true;
    });
    publish(&ctx.app, &session);
    let done = round::run(&ctx.app, &space, &session).await;
    session.set_status(|status| status.working = false);
    // Bỏ nối trong lúc lượt này còn chạy: không phải lỗi, chỉ là không còn gì để làm.
    if session.is_closed() {
        return current(ctx);
    }
    let counted = session.count_pending(&ctx.app, &space).await;
    publish(&ctx.app, &session);
    session.wake.notify_one();
    done?;
    counted?;
    current(ctx)
}

async fn now(ctx: Ctx, _: Nothing) -> Result<LinkState, ApiError> {
    run_now(&ctx).await
}

async fn pause(ctx: Ctx, _: Nothing) -> Result<LinkState, ApiError> {
    let (space, session) = linked(&ctx)?;
    ctx.db().pause_sync(&space.id, true)?;
    publish(&ctx.app, &session);
    current(&ctx)
}

async fn resume(ctx: Ctx, _: Nothing) -> Result<LinkState, ApiError> {
    let (space, session) = linked(&ctx)?;
    ctx.db().pause_sync(&space.id, false)?;
    session.wake.notify_one();
    publish(&ctx.app, &session);
    current(&ctx)
}

#[derive(Deserialize, TS)]
struct SetMode {
    mode: super::state::SyncMode,
}

async fn set_mode(ctx: Ctx, params: SetMode) -> Result<LinkState, ApiError> {
    let (space, session) = linked(&ctx)?;
    let mode = match params.mode {
        super::state::SyncMode::Auto => "auto",
        super::state::SyncMode::Manual => "manual",
    };
    ctx.db().set_sync_mode(&space.id, mode)?;
    session.wake.notify_one();
    publish(&ctx.app, &session);
    current(&ctx)
}

async fn disconnect(ctx: Ctx, _: Nothing) -> Result<(), ApiError> {
    let id = ctx.space()?.id.clone();
    ctx.app.sync().unlink(&ctx.app, &id).await
}

#[derive(Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum HeldReason {
    Broken,
    Newer,
    NotTaken,
    /// Chỉ có quyền xem.
    Denied,
    /// Server không nhận được bản này.
    Invalid,
}

/// Một phần tử đang chờ: chưa nhận về được, hoặc chưa gửi đi được.
#[derive(Serialize, TS)]
struct HeldItem {
    id: String,
    name: String,
    reason: HeldReason,
}

fn name_in(content: &s1post_wire::Content) -> String {
    let name = content.get("name").and_then(serde_json::Value::as_str);
    name.unwrap_or_default().to_owned()
}

async fn held(ctx: Ctx, _: Nothing) -> Result<Vec<HeldItem>, ApiError> {
    let (space, session) = linked(&ctx)?;
    let broken = session.status().broken;
    session
        .with_engine(&ctx.app, &space, move |engine, _| {
            let state = engine.state();
            // File hỏng không cho biết tên, nên gọi bằng tên lần cuối đọc được.
            let broken = broken.into_iter().map(|id| HeldItem {
                name: state
                    .base
                    .get(&id)
                    .map(|base| name_in(&base.content))
                    .unwrap_or_default(),
                id,
                reason: HeldReason::Broken,
            });
            let waiting = state.held.iter().map(|(id, held)| HeldItem {
                id: id.clone(),
                name: name_in(&held.remote.content),
                reason: match held.reason {
                    Reason::Broken => HeldReason::Broken,
                    Reason::Newer => HeldReason::Newer,
                    Reason::NotTaken => HeldReason::NotTaken,
                },
            });
            let refused = state.refused.iter().map(|(id, refused)| HeldItem {
                id: id.clone(),
                name: name_in(&refused.content),
                reason: match refused.why {
                    Refusal::Denied => HeldReason::Denied,
                    Refusal::Invalid => HeldReason::Invalid,
                },
            });
            Ok(waiting.chain(refused).chain(broken).collect())
        })
        .await
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct LogPage {
    /// Chỉ lấy những dòng cũ hơn dòng này.
    #[ts(as = "Option<f64>")]
    before: Option<i64>,
}

#[derive(Serialize, TS)]
struct LogEntry {
    #[ts(type = "number")]
    id: i64,
    #[ts(type = "number")]
    at: i64,
    what: String,
    item: String,
    kind: String,
    /// Tên phần tử, hoặc số đếm với dòng kể tổng.
    name: String,
    by: String,
}

async fn log(ctx: Ctx, params: LogPage) -> Result<Vec<LogEntry>, ApiError> {
    let id = ctx.space()?.id.clone();
    let rows = ctx.db().sync_log(&id, params.before, 100)?;
    Ok(rows
        .into_iter()
        .map(|row| LogEntry {
            id: row.id,
            at: row.at,
            what: row.what,
            item: row.item,
            kind: row.kind,
            name: row.name,
            by: row.by,
        })
        .collect())
}

#[derive(Deserialize, TS)]
struct AllowRemoval {
    /// `true` là đúng đã xóa, xóa cả trên server. `false` là lấy lại.
    allow: bool,
}

async fn allow_removal(ctx: Ctx, params: AllowRemoval) -> Result<LinkState, ApiError> {
    let (space, session) = linked(&ctx)?;
    let allow = params.allow;
    session
        .with_engine(&ctx.app, &space, move |engine, disk| {
            if allow {
                engine.allow_removals();
                Ok(())
            } else {
                engine.restore_removals(disk)
            }
        })
        .await?;
    session.set_status(|status| {
        status.stopped = None;
        status.removals.clear();
    });
    run_now(&ctx).await
}

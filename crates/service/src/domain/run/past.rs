//! Các lần đã chạy: xem lại, xóa, so với nhau.

use s1post_local::{RunDetail, now};
use s1post_store::new_id;
use serde::Deserialize;
use ts_rs::TS;

use super::{
    result::{Detail, OpenedRun, RunEntry, RunItemInfo, RunItemView, RunRow, RunSetup, RunState},
    tally::{RunSummary, Tally},
};
use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    domain::{history::UNDO, response::StoredResponse},
    route::{Nothing, Route},
};

/// Số dòng đọc mỗi lượt khi phải đi qua cả lần chạy.
const PAGE: u32 = 5000;

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("run.list", list),
        Route::new("run.open", open),
        Route::new("run.rows", rows),
        Route::new("run.item", item),
        Route::new("run.remove", remove),
        Route::new("run.restore", restore),
    ]
}

/// Mới chạy đứng trước.
async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<RunEntry>, ApiError> {
    ctx.blocking(|ctx| {
        let found = ctx.db().runs(&ctx.space()?.id)?;
        found.into_iter().map(RunEntry::read).collect()
    })
    .await
}

#[derive(Deserialize, TS)]
struct RunId {
    run: i64,
}

pub(crate) fn detail(ctx: &Ctx, run: i64) -> Result<RunDetail, ApiError> {
    ctx.db()
        .run(&ctx.space()?.id, run)?
        .ok_or_else(|| ApiError::not_found("this run no longer exists"))
}

pub(super) fn entry(ctx: &Ctx, run: i64) -> Result<RunEntry, ApiError> {
    RunEntry::read(detail(ctx, run)?.record)
}

async fn open(ctx: Ctx, params: RunId) -> Result<OpenedRun, ApiError> {
    ctx.blocking(move |ctx| opened(ctx, params.run)).await
}

pub(super) fn opened(ctx: &Ctx, run: i64) -> Result<OpenedRun, ApiError> {
    let detail = detail(ctx, run)?;
    let entry = RunEntry::read(detail.record)?;
    let setup: RunSetup = serde_json::from_value(detail.config)?;
    let items: Vec<RunItemInfo> = serde_json::from_value(detail.items)?;
    let summary = match detail.summary {
        Some(summary) => Some(serde_json::from_value(summary)?),
        None if entry.state == RunState::Running => None,
        // App tắt giữa chừng nên chưa ai tổng kết.
        None => Some(sum_up(ctx, run)?),
    };
    Ok(OpenedRun {
        entry,
        setup,
        items,
        summary,
    })
}

fn sum_up(ctx: &Ctx, run: i64) -> Result<RunSummary, ApiError> {
    let mut tally = Tally::default();
    each_row(ctx, run, |row| tally.add(&row))?;
    Ok(tally.summary())
}

pub(crate) fn each_row(ctx: &Ctx, run: i64, mut work: impl FnMut(RunRow)) -> Result<(), ApiError> {
    let mut from = 0;
    loop {
        let page = ctx.db().run_rows(run, from, PAGE)?;
        let Some(last) = page.last() else {
            return Ok(());
        };
        from = serde_json::from_str::<RunRow>(last)?.seq + 1;
        for text in &page {
            work(serde_json::from_str(text)?);
        }
    }
}

#[derive(Deserialize, TS)]
struct ReadRows {
    run: i64,
    /// Bắt đầu từ `seq` này.
    from: u32,
    limit: u32,
}

async fn rows(ctx: Ctx, params: ReadRows) -> Result<Vec<RunRow>, ApiError> {
    ctx.blocking(move |ctx| {
        detail(ctx, params.run)?;
        let found = ctx.db().run_rows(params.run, params.from, params.limit)?;
        let read = |text: &String| Ok(serde_json::from_str(text)?);
        found.iter().map(read).collect()
    })
    .await
}

#[derive(Deserialize, TS)]
struct RunItemId {
    run: i64,
    seq: u32,
}

/// Mọi chuyện của một request trong lần chạy. Body của nó được nạp vào bộ nhớ dưới `report.id`.
async fn item(ctx: Ctx, params: RunItemId) -> Result<RunItemView, ApiError> {
    ctx.blocking(move |ctx| {
        detail(ctx, params.run)?;
        let part = ctx
            .db()
            .run_item(params.run, params.seq)?
            .ok_or_else(|| ApiError::not_found("there is no result for this request"))?;
        let Detail {
            mut report,
            lines,
            body_dropped,
            data,
            ..
        } = serde_json::from_slice(&part.detail)?;
        report.id = new_id();
        if let Some(response) = report.response.as_ref().filter(|_| !body_dropped) {
            ctx.app.responses().put(
                &report.id,
                StoredResponse {
                    mime: response.mime.clone(),
                    kind: response.language,
                    body: part.body.unwrap_or_default().into(),
                    ..StoredResponse::default()
                },
            );
        }
        Ok(RunItemView {
            report,
            lines,
            body_saved: !body_dropped,
            data,
        })
    })
    .await
}

#[derive(Deserialize, TS)]
struct RunIds {
    runs: Vec<i64>,
}

/// Đưa lại được bằng `run.restore` trong một lúc. Lần đang chạy thì phải dừng trước.
async fn remove(ctx: Ctx, params: RunIds) -> Result<(), ApiError> {
    if ctx.app.runs().is_any_of(&params.runs) {
        return Err(ApiError::refused(
            "a run is still in progress; stop it before deleting",
        ));
    }
    ctx.blocking(move |ctx| Ok(ctx.db().remove_runs(&ctx.space()?.id, &params.runs)?))
        .await?;
    ctx.emit(AppEvent::RunsChanged);
    let app = ctx.app.downgrade();
    let removed_at = now();
    tokio::spawn(async move {
        tokio::time::sleep(UNDO).await;
        if let Some(app) = app.upgrade() {
            // Không xóa được thì lần mở app sau xóa.
            let _ = app.db().purge_runs(removed_at);
        }
    });
    Ok(())
}

async fn restore(ctx: Ctx, params: RunIds) -> Result<(), ApiError> {
    let restored = ctx
        .blocking(move |ctx| Ok(ctx.db().restore_runs(&ctx.space()?.id, &params.runs)?))
        .await?;
    if restored == 0 {
        return Err(ApiError::not_found(
            "these runs were permanently deleted and cannot be restored",
        ));
    }
    ctx.emit(AppEvent::RunsChanged);
    Ok(())
}

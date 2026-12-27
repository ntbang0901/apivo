//! Các lần mock đã chạy.

use s1post_local::MockRunRecord;
use s1post_mock::{MockCounts, running};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, AppEvent, ctx::Ctx};

#[derive(Deserialize, TS)]
pub(super) struct MockRunId {
    #[ts(type = "number")]
    run: i64,
}

pub(super) async fn clear(ctx: Ctx, params: MockRunId) -> Result<(), ApiError> {
    ctx.blocking(move |ctx| Ok(ctx.db().clear_mock_calls(&ctx.space()?.id, params.run)?))
        .await?;
    ctx.emit(AppEvent::MocksChanged);
    Ok(())
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct MockRuns {
    /// Bỏ trống là của mọi mock.
    mock: Option<String>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct MockRunView {
    #[ts(type = "number")]
    id: i64,
    mock: String,
    name: String,
    /// `app`, `cli` hoặc `run`.
    source: String,
    #[ts(type = "number")]
    at: i64,
    #[ts(type = "number | null")]
    ended_at: Option<i64>,
    /// `running`, `stopped` hoặc `interrupted`.
    state: String,
    port: u16,
    counts: MockCounts,
}

impl From<MockRunRecord> for MockRunView {
    fn from(run: MockRunRecord) -> Self {
        Self {
            id: run.id,
            mock: run.owner,
            name: run.name,
            source: run.source,
            at: run.at,
            ended_at: run.ended_at,
            state: run.state,
            port: run.port,
            counts: serde_json::from_value(run.counts).unwrap_or_default(),
        }
    }
}

/// Dòng lệnh bị giết thì không ai ghi là nó đã dừng, và lần chạy đó nằm "đang chạy" mãi.
async fn settle_dead(ctx: &Ctx, runs: &mut [MockRunRecord]) -> Result<(), ApiError> {
    let is_open = |run: &&mut MockRunRecord| run.source == "cli" && run.state == "running";
    if !runs.iter_mut().any(|run| is_open(&run)) {
        return Ok(());
    }
    let data = ctx.app.data_dir();
    running::all(data).await;
    let listed = running::listed(data);
    for run in runs.iter_mut().filter(is_open) {
        let is_alive = listed
            .iter()
            .any(|one| one.mock == run.owner && one.port == run.port);
        if !is_alive {
            ctx.db().finish_mock_run(run.id, "interrupted")?;
            run.state = "interrupted".into();
        }
    }
    Ok(())
}

pub(super) async fn runs(ctx: Ctx, params: MockRuns) -> Result<Vec<MockRunView>, ApiError> {
    let mut runs = ctx
        .blocking(move |ctx| {
            let space = &ctx.space()?.id;
            Ok(ctx.db().mock_runs(space, params.mock.as_deref())?)
        })
        .await?;
    settle_dead(&ctx, &mut runs).await?;
    Ok(runs.into_iter().map(MockRunView::from).collect())
}

#[derive(Deserialize, TS)]
pub(super) struct MockRunIds {
    #[ts(type = "number[]")]
    ids: Vec<i64>,
}

pub(super) async fn remove_runs(ctx: Ctx, params: MockRunIds) -> Result<(), ApiError> {
    ctx.blocking(move |ctx| {
        ctx.db().remove_mock_runs(&ctx.space()?.id, &params.ids)?;
        Ok(())
    })
    .await?;
    ctx.emit(AppEvent::MocksChanged);
    Ok(())
}

pub(super) async fn restore_runs(ctx: Ctx, params: MockRunIds) -> Result<(), ApiError> {
    ctx.blocking(move |ctx| {
        ctx.db().restore_mock_runs(&ctx.space()?.id, &params.ids)?;
        Ok(())
    })
    .await?;
    ctx.emit(AppEvent::MocksChanged);
    Ok(())
}

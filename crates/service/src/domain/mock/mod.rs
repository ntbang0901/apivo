//! Mocks: fake servers on this machine that answer with saved examples.

mod code;
mod files;
mod live;
mod make;
mod past;
mod plan;
mod point;
mod record;
mod runs;
mod scenario;
mod source;
mod state;
mod sync;

use s1post_mock::{CodeEndpoint, CodeProblem, EndpointView, code_endpoints};
use s1post_store::{Doc, MockFaults};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub(crate) use live::{Mocks, Opened, open, stop_here};
pub(crate) use make::detach_copy;
pub(crate) use point::forget_stale;
pub(crate) use record::settled;
pub use s1post_mock::MockCounts;

use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    route::{Nothing, Route},
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("mock.state", state),
        Route::new("mock.start", live::start),
        Route::new("mock.stop", live::stop),
        Route::new("mock.use", live::switch),
        Route::new("mock.renameScenario", scenario::rename),
        Route::new("mock.endpoints", endpoints),
        Route::new("mock.calls", past::calls),
        Route::new("mock.call", past::call),
        Route::new("mock.clear", runs::clear),
        Route::new("mock.runs", runs::runs),
        Route::new("mock.removeRuns", runs::remove_runs),
        Route::new("mock.restoreRuns", runs::restore_runs),
        Route::new("mock.make", make::make),
        Route::new("mock.exampleFrom", make::example_from),
        Route::new("mock.example", make::example),
        Route::new("mock.addresses", point::addresses),
        Route::new("mock.point", point::point),
        Route::new("run.bases", point::bases),
        Route::new("mock.toCode", to_code),
        Route::new("mock.sync", run_sync),
        Route::new("mock.syncPreview", sync_preview),
        Route::new("mock.states", state::states),
        Route::new("mock.setState", state::set_state),
        Route::new("mock.clearState", state::clear_state),
        Route::new("mock.files", files::files),
    ]
}

#[derive(Deserialize, TS)]
pub(crate) struct MockId {
    pub mock: String,
}

/// The wanted port is held by another program.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub(crate) struct PortBusy {
    pub port: u16,
    /// `null` when the program is unknown.
    pub holder: Option<String>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MockRunning {
    pub mock: String,
    /// `null` when another program on the machine runs this mock, such as `s1post mock run`.
    #[ts(type = "number | null")]
    pub run: Option<i64>,
    pub port: u16,
    pub url: String,
    /// Address for other machines on the network, when this run allows it.
    pub lan_url: Option<String>,
    pub scenario: String,
    /// Faults set for this run only.
    pub faults: Option<MockFaults>,
    pub busy: Option<PortBusy>,
    pub counts: MockCounts,
    /// Where the code is broken; the last working version still answers.
    pub problem: Option<CodeProblem>,
}

async fn state(ctx: Ctx, _: Nothing) -> Result<Vec<MockRunning>, ApiError> {
    live::all(&ctx).await
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct MockEndpoints {
    endpoints: Vec<EndpointView>,
    /// The address declared by `// @endpoint` in code.
    code: Vec<CodeEndpoint>,
    warnings: Vec<String>,
    /// Why the mock cannot run yet.
    problem: Option<String>,
}

async fn endpoints(ctx: Ctx, params: MockId) -> Result<MockEndpoints, ApiError> {
    let id = params.mock.clone();
    let code = ctx
        .files(move |files| {
            Ok(match files.get(&id)?.doc.as_ref() {
                Doc::Mock(doc) => code_endpoints(doc),
                _ => vec![],
            })
        })
        .await?;
    Ok(match plan::build(&ctx, &params.mock).await {
        Ok((plan, _)) => MockEndpoints {
            endpoints: plan.endpoints(),
            code,
            warnings: plan.warnings().to_vec(),
            problem: None,
        },
        Err(error) => MockEndpoints {
            endpoints: vec![],
            code,
            warnings: vec![],
            problem: Some(error.message),
        },
    })
}

#[derive(Serialize, TS)]
struct ToCode {
    /// What the code does differently from the old mock.
    warnings: Vec<String>,
}

/// Converts an example mock into code.
async fn to_code(ctx: Ctx, params: MockId) -> Result<ToCode, ApiError> {
    let warnings = code::to_code(&ctx, params.mock).await?;
    ctx.emit(AppEvent::MocksChanged);
    Ok(ToCode { warnings })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SyncMock {
    mock: String,
    /// Empty regenerates on its own when allowed.
    how: Option<sync::SyncChoice>,
}

async fn run_sync(ctx: Ctx, params: SyncMock) -> Result<sync::SyncState, ApiError> {
    Ok(sync::sync(&ctx, &params.mock, params.how).await)
}

async fn sync_preview(ctx: Ctx, params: MockId) -> Result<Vec<sync::SyncFile>, ApiError> {
    sync::preview(&ctx, &params.mock).await
}

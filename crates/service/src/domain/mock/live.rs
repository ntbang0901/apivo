//! Mocks the app is running.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock},
    time::Duration,
};

use apivo_local::NewMockRun;
use apivo_mock::{
    CodeProblem, Live, MockCounts, Options, Plan, PortChoice, RawCall, State, running,
};
use apivo_store::{MockAddress, MockAnswers, MockFaults};
use serde::Deserialize;
use tokio::task::JoinHandle;
use ts_rs::TS;

use super::{
    MockId, MockRunning, PortBusy, plan, point,
    record::{self, Hidden},
    source,
    state::{self, Keeper},
    sync,
};
use crate::{ApiError, AppEvent, app::WeakApp, ctx::Ctx, domain::workspace::real, event::Events};

/// Changes arriving within this window are batched.
const SETTLE: Duration = Duration::from_millis(50);
/// Mock code must run within this many `SETTLE` ticks, the watchdog for long-running code.
const PROBLEM_CHECKS: u32 = 220;

pub(super) struct Running {
    pub(super) live: Live,
    run: i64,
    lan: bool,
    counts: Arc<Mutex<MockCounts>>,
    mask: Arc<Hidden>,
    follow: Mutex<Option<JoinHandle<()>>>,
    written: Mutex<Option<JoinHandle<()>>>,
    /// The environment's local value points at this run's port.
    pointed: Mutex<Option<MockAddress>>,
    /// Stores code mock `pm.state` when it changes.
    keeper: Keeper,
    keeping: Mutex<Option<JoinHandle<()>>>,
    app: WeakApp,
    workspace: String,
    /// Goes with the mock: other programs stop seeing it.
    _listed: Option<running::Listed>,
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(follow) = lock(&self.follow).take() {
            follow.abort();
        }
        if let Some(keeping) = lock(&self.keeping).take() {
            keeping.abort();
        }
        if let Some(state) = self.live.state()
            && let Some(app) = self.app.upgrade()
        {
            // If the write fails the next run starts from the last record.
            let _ = self.keeper.close(app.db(), &state);
        }
        // However a mock stops (stop, delete, close workspace), its fallback port stops being
        // usable too.
        if let Some(address) = lock(&self.pointed).take()
            && let Some(app) = self.app.upgrade()
        {
            point::forget(&app, &self.workspace, address);
        }
    }
}

/// Keyed by workspace and mock ID.
#[derive(Default)]
pub(crate) struct Mocks {
    running: Mutex<HashMap<(String, String), Arc<Running>>>,
    /// Two quick Start clicks open only one port.
    starting: tokio::sync::Mutex<()>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Mocks {
    pub(super) fn get(&self, workspace: &str, mock: &str) -> Option<Arc<Running>> {
        let key = (workspace.to_owned(), mock.to_owned());
        lock(&self.running).get(&key).cloned()
    }

    /// Ports of mocks running in the app.
    pub fn port(&self, workspace: &str, mock: &str) -> Option<u16> {
        self.get(workspace, mock).map(|running| running.live.port())
    }

    pub(super) fn mask(&self, workspace: &str, mock: &str) -> Option<Arc<Hidden>> {
        Some(self.get(workspace, mock)?.mask.clone())
    }

    /// State of code mocks running in the app.
    pub fn state(&self, workspace: &str, mock: &str) -> Option<Arc<State>> {
        self.get(workspace, mock)?.live.state()
    }

    /// Unmasked calls of a live run.
    pub fn raw(&self, run: i64, seq: u64) -> Option<RawCall> {
        let running = lock(&self.running);
        running.values().find(|one| one.run == run)?.live.raw(seq)
    }

    fn remove(&self, workspace: &str, mock: &str) -> Option<Arc<Running>> {
        let key = (workspace.to_owned(), mock.to_owned());
        lock(&self.running).remove(&key)
    }

    /// Remembers environments pointed at the real port, to remove when the mock stops.
    pub fn pointed(&self, workspace: &str, mock: &str, address: MockAddress) {
        if let Some(running) = self.get(workspace, mock) {
            *lock(&running.pointed) = Some(address);
        }
    }

    /// Closing a workspace stops its mocks.
    pub fn stop_workspace(&self, workspace: &str) {
        lock(&self.running).retain(|(one, _), _| one != workspace);
    }
}

fn view(mock: &str, running: &Running) -> MockRunning {
    let port = running.live.port();
    let (scenario, faults) = running.live.scenario();
    let lan_url = running
        .lan
        .then(apivo_mock::port::lan_address)
        .flatten()
        .map(|address| format!("http://{address}:{port}"));
    MockRunning {
        mock: mock.to_owned(),
        run: Some(running.run),
        port,
        url: url(port),
        lan_url,
        scenario,
        faults,
        busy: running.live.busy().map(|busy| PortBusy {
            port: busy.port,
            holder: busy.holder.clone(),
        }),
        counts: lock(&running.counts).clone(),
        problem: running.live.code_problem(),
    }
}

pub(super) fn url(port: u16) -> String {
    format!("http://localhost:{port}")
}

/// Mocks of this workspace that are running, in other programs too.
pub(super) async fn all(ctx: &Ctx) -> Result<Vec<MockRunning>, ApiError> {
    let space = ctx.space()?;
    let own: Vec<(String, Arc<Running>)> = lock(&ctx.app.mocks().running)
        .iter()
        .filter(|((workspace, _), _)| *workspace == space.id)
        .map(|((_, mock), running)| (mock.clone(), running.clone()))
        .collect();
    let mut list: Vec<MockRunning> = own.iter().map(|(mock, one)| view(mock, one)).collect();
    let root = real(&space.root);
    for other in running::all(ctx.app.data_dir()).await {
        let is_here = real(&other.workspace) == root && other.pid != std::process::id();
        if is_here && !list.iter().any(|one| one.mock == other.mock) {
            list.push(MockRunning {
                mock: other.mock,
                run: None,
                port: other.port,
                url: url(other.port),
                lan_url: None,
                scenario: String::new(),
                faults: None,
                busy: None,
                counts: MockCounts::default(),
                problem: None,
            });
        }
    }
    list.sort_by(|a, b| a.mock.cmp(&b.mock));
    Ok(list)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct Start {
    mock: String,
    /// Lets other machines on the network call, for this run only.
    lan: Option<bool>,
}

pub(super) async fn start(ctx: Ctx, params: Start) -> Result<MockRunning, ApiError> {
    let space = ctx.space()?.clone();
    let mocks = ctx.app.mocks();
    let _one_at_a_time = mocks.starting.lock().await;
    if let Some(running) = mocks.get(&space.id, &params.mock) {
        return Ok(view(&params.mock, &running));
    }
    // Listen before reading files, so changes during port opening are not missed.
    let events = ctx.app.events();
    let lan = params.lan.unwrap_or(false);
    let token = running::new_token();
    // If the source changed since last time, run the new version right away.
    sync::sync(&ctx, &params.mock, None).await;
    let stop = stopper(ctx.app.downgrade(), space.id.clone(), params.mock.clone());
    let Opened {
        live,
        run,
        name,
        counts,
        mask,
        written,
    } = open(
        &ctx,
        &params.mock,
        "app",
        lan,
        token.clone(),
        Box::new(stop),
    )
    .await?;
    let keeper = Keeper {
        workspace: space.id.clone(),
        mock: params.mock.clone(),
        run,
        mask: mask.clone(),
    };
    let mut seen = 0;
    if let Some(state) = live.state() {
        state.load(state::kept(ctx.db(), &space.id, &params.mock)?);
        seen = state.version();
    }
    let listed = running::list_in(
        ctx.app.data_dir(),
        &running::Running {
            mock: params.mock.clone(),
            name,
            workspace: space.root.clone(),
            port: live.port(),
            token,
            pid: std::process::id(),
            command: false,
            started: None,
        },
    )
    .ok();
    let running = Arc::new(Running {
        live,
        run,
        lan,
        counts,
        mask,
        follow: Mutex::default(),
        written: Mutex::new(Some(written)),
        pointed: Mutex::default(),
        keeper,
        keeping: Mutex::default(),
        app: ctx.app.downgrade(),
        workspace: space.id.clone(),
        _listed: listed,
    });
    let key = (space.id.clone(), params.mock.clone());
    lock(&mocks.running).insert(key, running.clone());
    let follow = follow(
        ctx.app.downgrade(),
        space.id.clone(),
        params.mock.clone(),
        events,
    );
    *lock(&running.follow) = Some(tokio::spawn(follow));
    if let Some(state) = running.live.state() {
        let keeping = running
            .keeper
            .clone()
            .follow(ctx.app.downgrade(), state, seen);
        *lock(&running.keeping) = Some(tokio::spawn(keeping));
    }
    point::follow_port(&ctx, &params.mock, Some(running.live.port())).await?;
    ctx.emit(AppEvent::MocksChanged);
    Ok(view(&params.mock, &running))
}

pub(crate) struct Opened {
    pub live: Live,
    pub run: i64,
    pub name: String,
    /// Done when the mock has stopped and its log is written.
    pub written: JoinHandle<()>,
    counts: Arc<Mutex<MockCounts>>,
    mask: Arc<Hidden>,
}

/// Opens a port for a mock and starts logging. `source` is "run" when the mock lives only for one
/// collection run, and then any free port is used.
pub(crate) async fn open(
    ctx: &Ctx,
    mock: &str,
    source: &str,
    lan: bool,
    token: String,
    stop: Box<dyn Fn() + Send + Sync>,
) -> Result<Opened, ApiError> {
    let space = ctx.space()?.id.clone();
    let (plan, redactor) = plan::build(ctx, mock).await?;
    let name = plan.name.clone();
    let choice = match source {
        "run" => PortChoice::Any,
        _ => PortChoice::Wanted(plan.port),
    };
    let wanted = plan.port;
    let run = ctx.db().start_mock_run(
        &space,
        &NewMockRun {
            kind: "mock".into(),
            owner: mock.to_owned(),
            name: name.clone(),
            source: source.into(),
            port: wanted,
        },
    )?;
    let keep = ctx.app.settings().mocks.keep;
    ctx.db().trim_mock_runs(&space, mock, keep)?;
    let mask = Arc::new(Hidden(RwLock::new(redactor)));
    let (recorder, written) = record::start(ctx.app.downgrade(), space, run, stop);
    let counts = recorder.counts.clone();
    let options = Options {
        run: u64::try_from(run).unwrap_or_default(),
        lan,
        token,
        datasets: source::datasets(ctx),
    };
    let live = match Live::start(plan, choice, options, Arc::new(recorder), mask.clone()).await {
        Ok(live) => live,
        Err(error) => {
            ctx.db().finish_mock_run(run, "stopped")?;
            return Err(refused(wanted, &error));
        }
    };
    ctx.db().set_mock_run_port(run, live.port())?;
    Ok(Opened {
        written,
        live,
        run,
        name,
        counts,
        mask,
    })
}

fn refused(port: u16, error: &std::io::Error) -> ApiError {
    ApiError::refused(match error.kind() {
        std::io::ErrorKind::PermissionDenied => {
            format!(
                "this machine does not let the app listen on port {port}. Change the mock to port \
                 1024 or higher"
            )
        }
        _ => format!("could not open a port for the mock: {error}"),
    })
}

/// Another program asks to stop this mock.
fn stopper(app: WeakApp, workspace: String, mock: String) -> impl Fn() + Send + Sync {
    move || {
        if let Some(app) = app.upgrade()
            && app.mocks().remove(&workspace, &mock).is_some()
        {
            app.emit(Some(workspace.clone()), AppEvent::MocksChanged);
        }
    }
}

/// Rereads the plan when the collection, variables or mock change, without closing the port.
async fn follow(app: WeakApp, workspace: String, mock: String, mut events: Events) {
    while next_change(&mut events, &workspace).await.is_some() {
        // One save sends a few events, a Git pull hundreds: batch them and read once.
        let settled = tokio::time::Instant::now() + SETTLE;
        while let Ok(Some(())) =
            tokio::time::timeout_at(settled, next_change(&mut events, &workspace)).await
        {}
        let Some(app) = app.upgrade() else { return };
        let Some(running) = app.mocks().get(&workspace, &mock) else {
            return;
        };
        let ctx = Ctx {
            space: app.space(&workspace),
            app: app.clone(),
            monitor: None,
            agent: None,
        };
        if sync::follows_workspace(&ctx, &mock).await {
            sync::sync(&ctx, &mock, None).await;
        }
        match plan::build(&ctx, &mock).await {
            Ok((plan, redactor)) => {
                let before = running.live.code_problem();
                running.live.swap(plan);
                running.mask.replace(redactor);
                tell_problem(app.downgrade(), workspace.clone(), running.clone(), before);
            }
            Err(_) if is_gone(&ctx, &mock).await => {
                app.mocks().remove(&workspace, &mock);
                app.emit(Some(workspace.clone()), AppEvent::MocksChanged);
                return;
            }
            // While a file is half written keep the old plan.
            Err(_) => {}
        }
    }
}

/// New code is built in the background, so wait a bit and report when the problems have changed.
fn tell_problem(
    app: WeakApp,
    workspace: String,
    running: Arc<Running>,
    before: Option<CodeProblem>,
) {
    tokio::spawn(async move {
        for _ in 0..PROBLEM_CHECKS {
            tokio::time::sleep(SETTLE).await;
            if running.live.code_problem() != before {
                if let Some(app) = app.upgrade() {
                    app.emit(Some(workspace), AppEvent::MocksChanged);
                }
                return;
            }
        }
    });
}

/// Waits until something the mock's answers depend on changes. `None` when the app closed.
async fn next_change(events: &mut Events, workspace: &str) -> Option<()> {
    loop {
        let envelope = events.next().await?;
        let ours = envelope
            .workspace
            .as_deref()
            .is_none_or(|id| id == workspace);
        let matters = matches!(
            envelope.event,
            AppEvent::ItemsChanged { .. }
                | AppEvent::ValuesChanged { .. }
                | AppEvent::VaultChanged
                | AppEvent::Resync
        );
        if ours && matters {
            return Some(());
        }
    }
}

/// The mock or its collection is gone, so there is nothing to answer with.
async fn is_gone(ctx: &Ctx, mock: &str) -> bool {
    let id = mock.to_owned();
    let gone = ctx.files(move |files| {
        Ok(match Plan::doc(files, &id) {
            Ok(doc) => {
                doc.answers == MockAnswers::Examples
                    && doc
                        .collection
                        .as_deref()
                        .is_none_or(|collection| files.get(collection).is_err())
            }
            Err(apivo_mock::MockError::NotFound) => true,
            Err(_) => false,
        })
    });
    gone.await.unwrap_or(true)
}

pub(super) async fn stop(ctx: Ctx, params: MockId) -> Result<(), ApiError> {
    let space = ctx.space()?.clone();
    match ctx.app.mocks().remove(&space.id, &params.mock) {
        Some(running) => {
            running.live.stop().await;
            let written = lock(&running.written).take();
            drop(running);
            if let Some(written) = written {
                record::settled(written).await;
            }
            point::follow_port(&ctx, &params.mock, None).await?;
        }
        None => {
            let others = running::all(ctx.app.data_dir()).await;
            let root = real(&space.root);
            let mine =
                |one: &&running::Running| one.mock == params.mock && real(&one.workspace) == root;
            let Some(other) = others.iter().find(mine) else {
                return Ok(());
            };
            if !running::ask_to_stop(other).await {
                return Err(ApiError::refused(
                    "a mock started by another program cannot be stopped here. Stop it where it was started",
                ));
            }
        }
    }
    ctx.emit(AppEvent::MocksChanged);
    Ok(())
}

/// Stops these mocks if the app runs them, when they are about to leave the workspace.
pub(crate) async fn stop_here(ctx: &Ctx, mocks: &[String]) -> Result<(), ApiError> {
    let space = ctx.space()?.id.clone();
    for mock in mocks {
        if ctx.app.mocks().port(&space, mock).is_some() {
            stop(ctx.clone(), MockId { mock: mock.clone() }).await?;
        }
    }
    Ok(())
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct Switch {
    mock: String,
    scenario: String,
    /// For this run only; not written to the file.
    faults: Option<MockFaults>,
}

pub(super) async fn switch(ctx: Ctx, params: Switch) -> Result<MockRunning, ApiError> {
    let space = ctx.space()?.clone();
    let running = ctx
        .app
        .mocks()
        .get(&space.id, &params.mock)
        .ok_or_else(|| {
            ApiError::refused("the mock is no longer running. Press Start and switch again")
        })?;
    // The scenario may have just been saved before the mock reread it.
    if !running.live.plan().has_scenario(&params.scenario)
        && let Ok((plan, _)) = plan::build(&ctx, &params.mock).await
    {
        running.live.swap(plan);
    }
    if !running.live.plan().has_scenario(&params.scenario) {
        return Err(ApiError::refused(format!(
            "the mock has no scenario \"{}\"",
            params.scenario
        )));
    }
    running.live.use_scenario(&params.scenario, params.faults);
    ctx.emit(AppEvent::MocksChanged);
    Ok(view(&params.mock, &running))
}

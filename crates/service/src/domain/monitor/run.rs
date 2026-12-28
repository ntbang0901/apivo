//! Chạy một lượt của monitor, từ lúc giữ khóa tới lúc ghi kết quả.

use std::sync::Arc;

use s1post_local::now;
use s1post_store::MonitorEntry;
use serde::Deserialize;
use tokio::task::JoinHandle;
use ts_rs::TS;

use super::{
    OfMonitor,
    after::after,
    check,
    conditions::Since,
    config::config_of,
    locks,
    outcome::{Watch, finish},
    points::{MonitorPoint, PointOutcome},
    unreadable_file,
};
use crate::{
    ApiError, App,
    ctx::Ctx,
    domain::run::{
        self, By, StartRun,
        result::{RunEntry, RunTrigger},
    },
};

pub(crate) struct Order {
    pub trigger: RunTrigger,
    pub slot: Option<i64>,
    /// Không có người ngồi đó để trả lời câu hỏi.
    pub alone: bool,
    pub timeout_ms: Option<u32>,
    /// Đứng đầu ghi chú của lượt, chẳng hạn nhánh và commit của lần gọi từ CI.
    pub note: String,
}

pub(crate) enum Begun {
    /// Đã bắt đầu. `done` xong khi kết quả đã ghi.
    Running {
        entry: Box<RunEntry>,
        done: JoinHandle<Result<MonitorPoint, ApiError>>,
    },
    /// Không chạy được, và lượt đó đã được ghi lại.
    Blocked(Box<MonitorPoint>),
    /// Lượt trước của monitor này chưa xong.
    Busy,
}

/// Bắt đầu một lượt trong workspace của `ctx`.
pub(crate) async fn begin(ctx: &Ctx, monitor: &str, order: Order) -> Result<Begun, ApiError> {
    let space = &ctx.space()?.id;
    match locks::of_monitor(&ctx.app, space, monitor)? {
        Some(held) => begin_held(ctx, monitor, order, held).await,
        None => Ok(Begun::Busy),
    }
}

/// Như [`begin`] khi nơi gọi đã giữ khóa của monitor.
pub(super) async fn begin_held(
    ctx: &Ctx,
    monitor: &str,
    order: Order,
    held: locks::Held,
) -> Result<Begun, ApiError> {
    let space = ctx.space()?.id.clone();
    close_dead(&ctx.app, &space, monitor)?;
    let id = monitor.to_owned();
    let entry = ctx.files(move |files| files.monitor(&id).cloned()).await?;
    let MonitorEntry { doc, problem, .. } = entry;
    let of = Arc::new(OfMonitor::new(
        monitor,
        ctx.app.settings(),
        &doc.send,
        order.alone,
    ));
    let ctx = Ctx {
        monitor: Some(of.clone()),
        ..ctx.clone()
    };
    let blocked = |why: String| {
        let point = MonitorPoint {
            at: now(),
            slot: order.slot,
            trigger: order.trigger,
            outcome: PointOutcome::Blocked,
            note: why,
            ..MonitorPoint::default()
        };
        after(&ctx.app, &space, monitor, point).map(|point| Begun::Blocked(Box::new(point)))
    };
    if let Some(problem) = problem {
        let why = unreadable_file(&problem);
        return blocked(format!("the monitor file cannot be read: {why}"));
    }
    let config = config_of(&ctx, &doc, order.timeout_ms).await?;
    if order.alone {
        // Gửi nửa chừng rồi mới hỏng thì có thể đã tạo ra dữ liệu dở dang ở server.
        let found = check::problems(&ctx, monitor, &doc).await?;
        let why: Vec<&str> = found
            .iter()
            .filter(|one| one.blocks)
            .map(|one| one.text.as_str())
            .collect();
        if !why.is_empty() {
            return blocked(why.join("; "));
        }
    }
    let params = StartRun::of_monitor(doc.targets.clone(), config);
    let by = By {
        monitor: monitor.to_owned(),
        trigger: order.trigger,
        slot: order.slot,
    };
    let (entry, finished) = match run::launch(ctx.clone(), params, Some(by)).await {
        Ok(started) => started,
        Err(error) if order.alone => return blocked(error.message),
        Err(error) => return Err(error),
    };
    let watch = Watch {
        note: order.note,
        slot: order.slot,
        since: Since::now(),
    };
    let done = tokio::spawn(finish(ctx, of, finished, entry.clone(), watch, held));
    Ok(Begun::Running {
        entry: Box::new(entry),
        done,
    })
}

/// Giữ được khóa mà còn lần chạy "đang chạy" thì tiến trình chạy nó đã chết.
pub(super) fn close_dead(app: &App, space: &str, monitor: &str) -> Result<(), ApiError> {
    for run in app.db().interrupt_monitor_runs(space, monitor)? {
        let Some(detail) = app.db().run(space, run)? else {
            continue;
        };
        let entry = RunEntry::read(detail.record)?;
        let point = MonitorPoint {
            run: Some(run),
            at: entry.at,
            trigger: entry.trigger.unwrap_or_default(),
            outcome: PointOutcome::Stopped,
            note: "this run stopped midway because the app or machine shut down".into(),
            ..MonitorPoint::default()
        };
        after(app, space, monitor, point)?;
    }
    Ok(())
}

#[derive(Deserialize, TS)]
pub(super) struct MonitorId {
    pub id: String,
}

impl App {
    /// Chạy một monitor của workspace đang mở và đợi kết quả, cho dòng lệnh. Không hỏi gì.
    pub async fn run_monitor(
        &self,
        workspace: &str,
        monitor: &str,
        note: String,
        timeout_ms: Option<u32>,
    ) -> Result<MonitorPoint, ApiError> {
        let space = self
            .space(workspace)
            .ok_or_else(|| ApiError::not_found("this workspace is not open"))?;
        let ctx = Ctx {
            app: self.clone(),
            space: Some(space),
            monitor: None,
        };
        let order = Order {
            trigger: RunTrigger::Cli,
            slot: None,
            alone: true,
            timeout_ms,
            note,
        };
        match begin(&ctx, monitor, order).await? {
            Begun::Running { done, .. } => done.await?,
            Begun::Blocked(point) => Ok(*point),
            Begun::Busy => Err(ApiError::refused("this monitor is already running")),
        }
    }
}

/// Chạy ngay theo yêu cầu của người dùng. Trả về khi đã bắt đầu; kết quả tới qua sự kiện.
pub(super) async fn run_now(ctx: Ctx, params: MonitorId) -> Result<RunEntry, ApiError> {
    let order = Order {
        trigger: RunTrigger::Manual,
        slot: None,
        alone: false,
        timeout_ms: None,
        note: String::new(),
    };
    match begin(&ctx, &params.id, order).await? {
        Begun::Running { entry, .. } => Ok(*entry),
        Begun::Blocked(point) => Err(ApiError::refused(point.note)),
        Begun::Busy => Err(ApiError::refused("this monitor is already running")),
    }
}

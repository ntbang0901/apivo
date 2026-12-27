//! Chạy một lượt của monitor, từ lúc giữ khóa tới lúc ghi kết quả.

use std::{collections::HashSet, sync::Arc};

use s1post_local::now;
use s1post_runner::LOGIN_NEEDED;
use s1post_store::{MonitorDoc, MonitorEntry, RunConfig, RunCookies, Workspace};
use serde::Deserialize;
use tokio::{sync::oneshot, task::JoinHandle};
use ts_rs::TS;

use super::{
    OfMonitor,
    after::after,
    check,
    conditions::{self, Since},
    locks,
    points::{self, MOST_ITEMS, MonitorPoint, PointItem, PointOutcome},
};
use crate::{
    ApiError, App,
    ctx::Ctx,
    domain::run::{
        self, By, StartRun,
        result::{RowOutcome, RunEntry, RunItemInfo, RunState, RunTrigger},
        tally::RunSummary,
    },
};

/// Không nói gì thì một lượt được chạy chừng này.
const USUAL_LIMIT: u32 = 10 * 60 * 1000;
const SHORTEST_LIMIT: u32 = 1000;
const LONGEST_LIMIT: u32 = 60 * 60 * 1000;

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
        let why = format!("file của monitor không đọc được: {}", problem.message);
        return blocked(why);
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
            note: "lượt này dừng giữa chừng vì app hoặc máy tắt".into(),
            ..MonitorPoint::default()
        };
        after(app, space, monitor, point)?;
    }
    Ok(())
}

/// Cấu hình thật sự dùng để chạy.
pub(super) async fn config_of(
    ctx: &Ctx,
    doc: &MonitorDoc,
    timeout_ms: Option<u32>,
) -> Result<RunConfig, ApiError> {
    let mut config = doc.run.clone();
    // Monitor không được đụng tới cookie của người dùng, và cookie cũ không được làm nó đạt.
    config.cookies = RunCookies::Own;
    let limit = timeout_ms.unwrap_or(config.timeout_ms);
    config.timeout_ms = match limit {
        0 => USUAL_LIMIT,
        limit => limit.clamp(SHORTEST_LIMIT, LONGEST_LIMIT),
    };
    if !doc.known.is_empty() {
        let targets = doc.targets.clone();
        let known: HashSet<String> = doc.known.iter().cloned().collect();
        let unknown = ctx
            .files(move |files| {
                let found = requests_of(files, &targets);
                Ok(found
                    .into_iter()
                    .filter(|request| !known.contains(&request.id))
                    .map(|request| request.id)
                    .collect::<Vec<_>>())
            })
            .await?;
        config.skip.extend(unknown);
    }
    Ok(config)
}

/// Phạm vi mà người dùng đã chọn request trong đó: folder và collection là chính nó, còn chọn lẻ
/// từng request thì là cả collection chứa chúng.
pub(super) fn scope_of(files: &Workspace, targets: &[String]) -> Vec<String> {
    let widened = targets.iter().map(|id| {
        let is_request = files
            .get(id)
            .is_ok_and(|entry| matches!(entry.doc.as_ref(), s1post_store::Doc::Request(_)));
        let top = is_request.then(|| files.lineage(id).last().map(|top| top.id.clone()));
        top.flatten().unwrap_or_else(|| id.clone())
    });
    widened.collect()
}

/// Mọi request nằm trong những thứ monitor chạy, theo thứ tự trong cây.
pub(super) struct Found {
    pub id: String,
    pub name: String,
    pub method: String,
    /// Tên collection, rồi tới các folder.
    pub path: Vec<String>,
}

pub(super) fn requests_of(files: &Workspace, targets: &[String]) -> Vec<Found> {
    let mut found = vec![];
    let mut seen = HashSet::new();
    let mut waiting: Vec<&str> = targets.iter().rev().map(String::as_str).collect();
    while let Some(id) = waiting.pop() {
        let Ok(entry) = files.get(id) else { continue };
        if !seen.insert(id) {
            continue;
        }
        if let s1post_store::Doc::Request(request) = entry.doc.as_ref() {
            let mut path: Vec<String> = files
                .lineage(id)
                .into_iter()
                .skip(1)
                .map(|entry| entry.doc.name().to_owned())
                .collect();
            path.reverse();
            found.push(Found {
                id: id.to_owned(),
                name: request.name.clone(),
                method: request.method.clone(),
                path,
            });
        }
        waiting.extend(entry.children.iter().rev().map(String::as_str));
    }
    found
}

/// Những gì cần nhớ từ lúc lượt bắt đầu để đọc đúng kết quả của nó.
struct Watch {
    note: String,
    slot: Option<i64>,
    since: Since,
}

impl Watch {
    /// Lượt theo giờ hỏng vì máy chứ không vì server thì không được tính là server hỏng.
    fn excuse(&self, app: &App, point: &mut MonitorPoint) {
        if self.slot.is_none() || point.outcome != PointOutcome::Error {
            return;
        }
        if conditions::has_slept(app, &self.since) {
            point.outcome = PointOutcome::Slept;
            point.note = "máy ngủ giữa lúc đang chạy".into();
        } else if point.items.iter().all(|item| item.1.is_none()) && !conditions::has_route(app) {
            point.outcome = PointOutcome::Offline;
            point.note = "máy không có mạng".into();
        }
    }
}

async fn finish(
    ctx: Ctx,
    of: Arc<OfMonitor>,
    finished: oneshot::Receiver<RunEntry>,
    started: RunEntry,
    watch: Watch,
    held: locks::Held,
) -> Result<MonitorPoint, ApiError> {
    let ended = finished.await.ok();
    let point = ctx
        .blocking(move |ctx| {
            let space = &ctx.space()?.id;
            let mut point = match ended {
                Some(entry) => point_of(ctx, &of, &entry)?,
                None => MonitorPoint {
                    run: Some(started.id),
                    at: started.at,
                    trigger: started.trigger.unwrap_or_default(),
                    outcome: PointOutcome::Error,
                    note: "không ghi được kết quả của lần chạy".into(),
                    ..MonitorPoint::default()
                },
            };
            point.slot = watch.slot;
            watch.excuse(&ctx.app, &mut point);
            if !watch.note.is_empty() {
                point.note = match point.note.as_str() {
                    "" => watch.note,
                    problem => format!("{} · {problem}", watch.note),
                };
            }
            after(&ctx.app, space, &of.id, point)
        })
        .await;
    drop(held);
    point
}

fn point_of(ctx: &Ctx, of: &OfMonitor, entry: &RunEntry) -> Result<MonitorPoint, ApiError> {
    let detail = run::detail(ctx, entry.id)?;
    let items: Vec<RunItemInfo> = serde_json::from_value(detail.items)?;
    let summary: RunSummary = match detail.summary {
        Some(summary) => serde_json::from_value(summary)?,
        None => RunSummary::default(),
    };
    let mut steps: Vec<Step> = vec![];
    let mut first_problem = None;
    let mut login = None;
    let mut script_error = false;
    run::each_row(ctx, entry.id, |row| {
        if row.outcome == RowOutcome::Skipped {
            return;
        }
        let info = items.get(row.item as usize);
        let name = info.map(|info| info.name.clone()).unwrap_or_default();
        let outcome = match row.outcome {
            RowOutcome::Error => PointOutcome::Error,
            RowOutcome::Failed => PointOutcome::Failed,
            RowOutcome::Passed | RowOutcome::Skipped => PointOutcome::Passed,
        };
        script_error |= row.outcome == RowOutcome::Failed && row.passed >= row.tests;
        if let Some(problem) = &row.problem {
            if problem.starts_with(LOGIN_NEEDED) && login.is_none() {
                login = Some(format!(
                    "{name}: {problem}. Mở app rồi gửi request này một lần để đăng nhập lại"
                ));
            }
            first_problem.get_or_insert_with(|| format!("{name}: {problem}"));
        }
        let id = info.and_then(|info| info.id.clone()).unwrap_or_default();
        Step::add(&mut steps, id, row.status, row.elapsed, outcome);
    })?;
    let requests = steps.iter().map(|step| step.count).sum();
    let bad = steps.iter().map(|step| step.bad).sum();
    let times: Vec<u32> = steps.iter().flat_map(|step| step.times.clone()).collect();
    let refused = of.refusals();
    let outcome = match entry.state {
        RunState::Stopped => PointOutcome::Stopped,
        _ if !refused.is_empty() || login.is_some() => PointOutcome::Blocked,
        RunState::TimedOut => PointOutcome::TimedOut,
        RunState::Interrupted => PointOutcome::Error,
        _ if entry.counts.errors > 0 || script_error => PointOutcome::Error,
        _ if entry.counts.failed > 0 || entry.counts.tests_failed > 0 => PointOutcome::Failed,
        _ => PointOutcome::Passed,
    };
    let note = match outcome {
        PointOutcome::Passed => summary.write_error.clone().unwrap_or_default(),
        PointOutcome::Stopped => "đã dừng giữa chừng".into(),
        PointOutcome::Blocked => refused.first().cloned().or(login).unwrap_or_default(),
        PointOutcome::TimedOut => "quá thời gian cho một lượt".into(),
        _ => first_problem.or(summary.stopped_by).unwrap_or_default(),
    };
    Ok(MonitorPoint {
        id: 0,
        run: Some(entry.id),
        at: entry.at,
        slot: None,
        trigger: entry.trigger.unwrap_or_default(),
        outcome,
        note,
        elapsed: millis(entry.elapsed),
        requests,
        bad,
        tests: entry.counts.tests,
        tests_failed: entry.counts.tests_failed,
        average: points::average(&times),
        items: steps.into_iter().take(MOST_ITEMS).map(Step::item).collect(),
    })
}

fn millis(value: f64) -> u32 {
    // Đủ cho hơn 49 ngày, và `as` đã chặn hai đầu.
    value.round() as u32
}

/// Một request qua mọi vòng của một lượt.
struct Step {
    id: String,
    status: Option<u16>,
    times: Vec<u32>,
    count: u32,
    bad: u32,
    worst: PointOutcome,
}

impl Step {
    fn add(
        steps: &mut Vec<Step>,
        id: String,
        status: Option<u16>,
        elapsed: f64,
        outcome: PointOutcome,
    ) {
        let at = steps.iter().position(|step| step.id == id);
        let step = match at {
            Some(at) => &mut steps[at],
            None => {
                steps.push(Step {
                    id,
                    status: None,
                    times: vec![],
                    count: 0,
                    bad: 0,
                    worst: PointOutcome::Passed,
                });
                let last = steps.len() - 1;
                &mut steps[last]
            }
        };
        step.count += 1;
        step.bad += u32::from(outcome.is_failure());
        if status.is_some() {
            step.status = status;
            step.times.push(millis(elapsed));
        }
        // Không gửi được nói nhiều hơn test hỏng.
        if outcome == PointOutcome::Error || step.worst == PointOutcome::Passed {
            step.worst = outcome;
        }
    }

    fn item(self) -> PointItem {
        let average = points::average(&self.times).unwrap_or_default();
        PointItem(self.id, self.status, average, self.worst)
    }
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
            .ok_or_else(|| ApiError::not_found("chưa mở workspace này"))?;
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
            Begun::Busy => Err(ApiError::refused("monitor này đang chạy")),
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
        Begun::Busy => Err(ApiError::refused("monitor này đang chạy")),
    }
}

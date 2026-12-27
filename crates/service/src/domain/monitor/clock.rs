//! Đồng hồ: tới giờ thì chạy, lỡ giờ thì ghi lại. App giữ nó khi đang mở; không thì tiến trình nền gọi
//! [`App::tick`]. Chỉ nơi giữ `monitor.lock` mới chạy theo lịch.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::Duration,
};

use s1post_local::{MonitorRow, PointFilter, now};
use s1post_monitor::{Awake, Schedule, keep_awake, keep_responsive};
use s1post_store::{Missed, MonitorEntry, Workspace, read_monitors};
use serde_json::json;
use tokio::{
    sync::Semaphore,
    task::{JoinHandle, JoinSet},
};

use super::{
    after::after,
    background, conditions,
    edit::signature,
    locks,
    points::{MonitorPoint, PointOutcome},
    run::{Begun, Order, begin_held, close_dead},
};
use crate::{
    ApiError, App, AppEvent,
    ctx::Ctx,
    domain::{run::result::RunTrigger, trash::DAY},
    space::{Space, lock},
};

/// Thức dậy ít nhất từng này một lần. Máy ngủ thì đồng hồ của tokio đứng, nên không hẹn xa.
const WAKE: Duration = Duration::from_secs(15);
/// Tiến trình khác đang giữ đồng hồ thì thử lại sau chừng này.
const RETRY: Duration = Duration::from_secs(2);
/// Trễ hơn thế này là lượt đã lỡ.
const LATE: i64 = 3 * 60 * 1000;
const AT_ONCE: usize = 4;
pub(crate) struct Clock {
    /// Khóa nói rằng tiến trình này đang giữ giờ.
    held: Mutex<Option<locks::Held>>,
    at_once: Arc<Semaphore>,
    /// Monitor có lượt tới giờ trong lúc lượt trước còn chạy.
    waited: Mutex<HashSet<(String, String)>>,
    /// Chạy theo lịch dù đang tắt trên máy này, kèm mốc giờ cuối đã nhận.
    extra: Mutex<HashMap<(String, String), i64>>,
    /// Chỉ chạy monitor của những workspace này. `None` là mọi workspace.
    only: Mutex<Option<HashSet<String>>>,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            held: Mutex::default(),
            at_once: Arc::new(Semaphore::new(AT_ONCE)),
            waited: Mutex::default(),
            extra: Mutex::default(),
            only: Mutex::default(),
        }
    }
}

impl App {
    /// Một lượt của đồng hồ tại thời điểm `at`, đợi mọi lần chạy nó khởi động xong. Không làm gì khi
    /// tiến trình khác đang giữ giờ.
    ///
    /// Trong lúc đợi vẫn xét giờ tiếp: hệ điều hành không gọi thêm tiến trình nào khi tiến trình này
    /// còn sống, nên một lượt chạy lâu sẽ giữ chân mọi monitor khác.
    pub async fn tick(&self, at: i64) -> Result<(), ApiError> {
        self.mark_tick()?;
        if !self.own_clock()? {
            return Ok(());
        }
        let started = tokio::time::Instant::now();
        let mut running = JoinSet::new();
        loop {
            let now_at = at + i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX);
            let found = pass(self, now_at).await;
            let (runs, next, failed) = match found {
                Ok(pass) => (pass.runs, pass.next, None),
                // Những lượt đang chạy dở vẫn phải xong.
                Err(error) => (vec![], None, Some(error)),
            };
            for run in runs {
                running.spawn(run);
            }
            if running.is_empty() {
                return failed.map_or(Ok(()), Err);
            }
            // Lượt nào xong cũng xét lại, vì có thể monitor đó đã tới giờ trong lúc đang chạy.
            tokio::select! {
                _ = running.join_next() => {}
                () = tokio::time::sleep(pause(next, now_at)) => {}
            }
            self.mark_tick()?;
        }
    }

    /// Nơi bật chạy nền nhìn dấu này để biết hệ điều hành đã thật sự gọi được.
    fn mark_tick(&self) -> Result<(), ApiError> {
        let mark = json!({ "at": now(), "version": env!("CARGO_PKG_VERSION") });
        Ok(self.db().set_state("", "monitorTick", Some(&mark))?)
    }

    /// Giữ giờ cho tới khi app tắt. Phải gọi bên trong tokio.
    pub fn keep_time(&self) {
        self.hear_others();
        // `monitor watch` giới hạn workspace không phải là app, nên không được trỏ việc chạy nền về nó.
        if lock(&self.clock().only).is_none() {
            let installed = self.clone();
            tokio::task::spawn_blocking(move || background::repoint(&installed));
        }
        let app = self.downgrade();
        tokio::spawn(async move {
            let mut ready: Option<Awake> = None;
            loop {
                let Some(app) = app.upgrade() else { return };
                let pause = match wake(&app).await {
                    Ok(wake) => {
                        // Có monitor đang đợi giờ thì xin hệ điều hành đừng hãm app lại.
                        ready = match wake.has_enabled {
                            true => ready.or_else(|| Some(keep_responsive())),
                            false => None,
                        };
                        wake.pause
                    }
                    Err(error) => {
                        app.diary().note(&format!("monitor: {}", error.message));
                        WAKE
                    }
                };
                drop(app);
                tokio::time::sleep(pause).await;
            }
        });
    }

    /// Báo cho các cửa sổ khi tiến trình khác vừa ghi vào dữ liệu, chẳng hạn lượt chạy nền.
    pub fn hear_others(&self) {
        let app = self.downgrade();
        tokio::spawn(async move {
            let mut seen = None;
            loop {
                let Some(app) = app.upgrade() else { return };
                // Ghi nhớ cả khi chưa ai nghe, để cửa sổ vừa nối vào không lỡ lần ghi ngay sau đó.
                if let Ok(version) = app.db().data_version()
                    && seen
                        .replace(version)
                        .is_some_and(|before| before != version)
                    && app.is_heard()
                {
                    app.emit(None, AppEvent::MonitorsChanged);
                    app.emit(None, AppEvent::RunsChanged);
                }
                drop(app);
                tokio::time::sleep(RETRY).await;
            }
        });
    }

    /// Chỉ giữ giờ cho các workspace này, và chạy thêm những monitor trong `also` dù máy chưa bật.
    pub fn watch_only(&self, only: Option<HashSet<String>>, also: Vec<(String, String)>) {
        *lock(&self.clock().only) = only;
        let from = now();
        *lock(&self.clock().extra) = also.into_iter().map(|key| (key, from)).collect();
    }

    /// Tiến trình này có đang giữ giờ không. Chưa ai giữ thì giữ luôn.
    pub fn own_clock(&self) -> Result<bool, ApiError> {
        let mut held = lock(&self.clock().held);
        if held.is_none() {
            *held = locks::try_take(&self.data_dir().join("monitor.lock"))?;
        }
        Ok(held.is_some())
    }
}

struct Wake {
    pause: Duration,
    has_enabled: bool,
}

async fn wake(app: &App) -> Result<Wake, ApiError> {
    if !app.own_clock()? {
        return Ok(Wake {
            pause: RETRY,
            has_enabled: false,
        });
    }
    let pass = pass(app, now()).await?;
    Ok(Wake {
        pause: pause(pass.next, now()),
        has_enabled: pass.has_enabled,
    })
}

/// Ngủ tới ngay sau mốc giờ `next`, nhưng không quá [`WAKE`].
fn pause(next: Option<i64>, now: i64) -> Duration {
    let until = next.and_then(|next| u64::try_from(next - now).ok());
    until
        .map_or(WAKE, |left| Duration::from_millis(left + 20))
        .min(WAKE)
}

#[derive(Default)]
struct Pass {
    runs: Vec<JoinHandle<()>>,
    /// Mốc giờ sớm nhất sắp tới.
    next: Option<i64>,
    has_enabled: bool,
}

async fn pass(app: &App, at: i64) -> Result<Pass, ApiError> {
    recover(app)?;
    let days = i64::from(app.settings().trash_days);
    if days > 0 {
        app.db().purge_monitors(at - days * DAY)?;
    }
    let mut rows = app.db().enabled_monitors()?;
    let extra = lock(&app.clock().extra).clone();
    for ((workspace, monitor), handled) in extra {
        let is_listed = rows
            .iter()
            .any(|row| row.workspace == workspace && row.monitor == monitor);
        if !is_listed {
            rows.push(MonitorRow {
                workspace,
                monitor,
                enabled: false,
                since: handled,
                handled,
                schedule: String::new(),
                failures: 0,
                health: "unknown".into(),
                removed_at: None,
                removed: None,
                removed_path: None,
            });
        }
    }
    if let Some(only) = &*lock(&app.clock().only) {
        rows.retain(|row| only.contains(&row.workspace));
    }
    let mut pass = Pass {
        has_enabled: !rows.is_empty(),
        ..Pass::default()
    };
    let mut folders: HashMap<String, Result<Vec<MonitorEntry>, String>> = HashMap::new();
    for row in rows {
        if !folders.contains_key(&row.workspace) {
            let found = files_of(app, &row.workspace).await;
            folders.insert(row.workspace.clone(), found);
        }
        let entry = match &folders[&row.workspace] {
            Ok(entries) => entries.iter().find(|entry| entry.id == row.monitor),
            Err(why) => {
                unreadable(app, &row, why, at)?;
                continue;
            }
        };
        // File đã mất thì không chạy, nhưng những gì máy đã ghi vẫn còn cho tới khi file trở lại.
        let Some(entry) = entry else { continue };
        if let Some(due) = one(app, &row, entry, at, &mut pass.next)? {
            pass.runs.push(tokio::spawn(run_due(app.clone(), due)));
        }
    }
    Ok(pass)
}

/// Chỉ đọc `monitors/`, không đọc cả workspace.
async fn files_of(app: &App, workspace: &str) -> Result<Vec<MonitorEntry>, String> {
    let row = app
        .db()
        .workspace(workspace)
        .map_err(|error| error.to_string())?;
    let path = row.ok_or("app không còn nhớ workspace này")?.path;
    let read = tokio::task::spawn_blocking(move || {
        let root = std::path::Path::new(&path);
        if !Workspace::is_workspace(root) {
            return Err(format!(
                "không thấy workspace ở {path}. Ổ đĩa đã gắn chưa, hoặc hệ điều hành đã cho app đọc thư mục đó chưa?"
            ));
        }
        read_monitors(root).map_err(|error| error.to_string())
    });
    read.await.map_err(|error| error.to_string())?
}

/// Ghi một lượt bị chặn cho mỗi chuỗi lần hỏng cùng lý do, không phải mỗi lần thức dậy.
fn record_once(app: &App, row: &MonitorRow, at: i64, note: String) -> Result<(), ApiError> {
    let newest = PointFilter {
        limit: Some(1),
        ..PointFilter::default()
    };
    let last = app.db().points(&row.workspace, &row.monitor, &newest)?;
    if last.first().is_some_and(|last| last.point.note == note) {
        return Ok(());
    }
    let point = MonitorPoint {
        at,
        outcome: PointOutcome::Blocked,
        note,
        ..MonitorPoint::default()
    };
    after(app, &row.workspace, &row.monitor, point).map(drop)
}

/// Không đọc được file thì theo lịch máy đã nhớ, để mỗi mốc giờ lỡ được nói ra một lần.
fn unreadable(app: &App, row: &MonitorRow, why: &str, at: i64) -> Result<(), ApiError> {
    let due = row
        .schedule
        .split_once('|')
        .and_then(|(cron, zone)| Schedule::parse(cron, zone).ok())
        .and_then(|cron| cron.slots(row.handled.max(row.since), at));
    match due {
        Some(slots)
            if app
                .db()
                .claim_slot(&row.workspace, &row.monitor, slots.last)? =>
        {
            record_once(app, row, at, why.to_owned())
        }
        _ => Ok(()),
    }
}

struct Due {
    workspace: String,
    monitor: String,
    slot: i64,
    held: locks::Held,
}

/// Xét một monitor tại `at`. Trả về lượt phải chạy bây giờ.
fn one(
    app: &App,
    row: &MonitorRow,
    entry: &MonitorEntry,
    at: i64,
    next: &mut Option<i64>,
) -> Result<Option<Due>, ApiError> {
    if let Some(problem) = &entry.problem {
        let note = format!("file của monitor không đọc được: {}", problem.message);
        record_once(app, row, at, note)?;
        return Ok(None);
    }
    let schedule = &entry.doc.schedule;
    let db = app.db();
    let key = (row.workspace.clone(), row.monitor.clone());
    // Đổi lịch thì tính từ bây giờ, không chạy bù theo lịch mới cho quãng đã qua.
    if row.enabled && row.schedule != signature(schedule) {
        db.enable_monitor(&row.workspace, &row.monitor, true, &signature(schedule), at)?;
        return Ok(None);
    }
    let cron = schedule.cron.trim();
    if cron.is_empty() {
        return Ok(None);
    }
    let cron = match Schedule::parse(cron, &schedule.timezone) {
        Ok(cron) => cron,
        Err(error) => {
            record_once(app, row, at, error.to_string())?;
            return Ok(None);
        }
    };
    let soonest = cron.next(at, 1).first().copied();
    *next = [*next, soonest].into_iter().flatten().min();
    if row.handled > at + DAY {
        db.rewind_slot(&row.workspace, &row.monitor, at)?;
        return Ok(None);
    }
    let Some(slots) = cron.slots(row.handled.max(row.since), at) else {
        return Ok(None);
    };
    let Some(held) = locks::of_monitor(app, &row.workspace, &row.monitor)? else {
        lock(&app.clock().waited).insert(key);
        return Ok(None);
    };
    if row.enabled {
        if !db.claim_slot(&row.workspace, &row.monitor, slots.last)? {
            return Ok(None);
        }
    } else {
        lock(&app.clock().extra).insert(key.clone(), slots.last);
    }
    let waited = lock(&app.clock().waited).remove(&key);
    if slots.count >= 2 || at - slots.last > LATE {
        let why = match waited {
            true => "lượt trước chạy chưa xong",
            false => "máy tắt, ngủ hoặc app không mở",
        };
        let skips = schedule.missed == Missed::Skip;
        let then = if skips {
            "không chạy bù"
        } else {
            "chạy bù một lần"
        };
        let point = MonitorPoint {
            at,
            slot: Some(slots.last),
            outcome: PointOutcome::Missed,
            note: format!("lỡ {} lượt vì {why}; {then}", slots.count),
            ..MonitorPoint::default()
        };
        after(app, &row.workspace, &row.monitor, point)?;
        if skips {
            return Ok(None);
        }
    }
    Ok(Some(Due {
        workspace: row.workspace.clone(),
        monitor: row.monitor.clone(),
        slot: slots.last,
        held,
    }))
}

/// Lần chạy còn ghi "đang chạy" mà khóa của monitor không ai giữ là của một tiến trình đã chết.
fn recover(app: &App) -> Result<(), ApiError> {
    for (workspace, monitor) in app.db().running_monitors()? {
        if let Some(_held) = locks::of_monitor(app, &workspace, &monitor)? {
            close_dead(app, &workspace, &monitor)?;
        }
    }
    Ok(())
}

/// Workspace để chạy: cái đang mở thì dùng chung, không thì mở riêng cho lượt này.
async fn workspace_of(app: &App, id: &str) -> Result<Ctx, ApiError> {
    let space = match app.space(id) {
        // Mở bằng `attach` thì không ai nghe thay đổi, mà `monitor watch` giữ nó mở rất lâu.
        Some(space) if !space.is_watched() => {
            let (app, stale) = (app.clone(), space.clone());
            tokio::task::spawn_blocking(move || stale.edit(&app, |files| files.reload().map(drop)))
                .await??;
            space
        }
        Some(space) => space,
        None => {
            let row = app.db().workspace(id)?;
            let path = row
                .ok_or_else(|| ApiError::not_found("app không còn nhớ workspace này"))?
                .path;
            let files = tokio::task::spawn_blocking(move || Workspace::open(path)).await??;
            Space::quiet(app, id.to_owned(), files)?
        }
    };
    Ok(Ctx {
        app: app.clone(),
        space: Some(space),
        monitor: None,
    })
}

async fn run_due(app: App, due: Due) {
    let Due {
        workspace,
        monitor,
        slot,
        held,
    } = due;
    let at_once = app.clock().at_once.clone();
    let _turn = at_once.acquire_owned().await;
    // Không có đường ra thì đợi một lúc rồi vẫn chạy, vì đích có thể là máy này.
    let waiting = tokio::time::Instant::now();
    let wait = conditions::network_wait(&app);
    while !conditions::has_route(&app) && waiting.elapsed() < wait {
        tokio::time::sleep(RETRY.min(wait / 10)).await;
    }
    let _awake = keep_awake();
    let mut held = Some(held);
    // Máy ngủ giữa chừng thì chạy lại đúng một lần.
    for _ in 0..2 {
        let held = match held.take() {
            Some(held) => held,
            None => match locks::of_monitor(&app, &workspace, &monitor) {
                Ok(Some(held)) => held,
                _ => return,
            },
        };
        let order = Order {
            trigger: RunTrigger::Schedule,
            slot: Some(slot),
            alone: true,
            timeout_ms: None,
            note: String::new(),
        };
        let begun = match workspace_of(&app, &workspace).await {
            Ok(ctx) => begin_held(&ctx, &monitor, order, held).await,
            Err(error) => {
                let point = MonitorPoint {
                    at: now(),
                    slot: Some(slot),
                    outcome: PointOutcome::Blocked,
                    note: error.message,
                    ..MonitorPoint::default()
                };
                let _ = after(&app, &workspace, &monitor, point);
                return;
            }
        };
        match begun {
            Ok(Begun::Running { done, .. }) => match done.await {
                Ok(Ok(point)) if point.outcome == PointOutcome::Slept => continue,
                _ => return,
            },
            Ok(_) => return,
            Err(error) => {
                app.diary().note(&format!("monitor: {}", error.message));
                return;
            }
        }
    }
}

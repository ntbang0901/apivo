//! Một workspace đang nối: máy đồng bộ của nó, và điều giao diện cần biết.

use std::{
    collections::VecDeque,
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use s1post_local::{ChangeKind, now};
use s1post_sync::{Engine, Trouble, operations};
use tokio::sync::Notify;

use super::{
    disk::{AppDisk, Memory},
    questions::Undo,
    state::{LinkState, Removal, StopReason},
};
use crate::{ApiError, App, ctx::Ctx, space::Space};

#[derive(Default)]
pub(crate) struct Core {
    engine: Option<Engine>,
    memory: Memory,
}

/// Phần trạng thái không nằm trong SQLite.
#[derive(Clone, Default)]
pub(crate) struct Status {
    pub working: bool,
    pub offline: bool,
    pub signed_out: bool,
    pub stopped: Option<StopReason>,
    pub message: Option<String>,
    pub pending: u32,
    pub questions: u32,
    pub held: u32,
    /// Phần tử có file đang hỏng ở máy này, nên thay đổi trong đó chưa gửi được.
    pub broken: Vec<String>,
    pub removals: Vec<Removal>,
    /// Phần tử đang có câu hỏi mở.
    pub asking: Vec<String>,
}

pub(crate) struct Session {
    pub workspace: String,
    core: Mutex<Core>,
    /// Mỗi lúc một lượt đồng bộ.
    pub round: tokio::sync::Mutex<()>,
    /// Có việc cần làm ngay: người dùng bấm, server báo, hay vừa trả lời.
    pub wake: Notify,
    /// File trong workspace vừa đổi.
    pub local: Notify,
    status: Mutex<Status>,
    /// Lần chọn gần đây, để hoàn tác.
    pub undo: Mutex<VecDeque<Undo>>,
    closed: AtomicBool,
    /// Đã có một lượt báo đang chờ tới giờ.
    pub telling: AtomicBool,
    /// Bản đã báo cho giao diện lần cuối.
    pub told: Mutex<Option<LinkState>>,
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn not_connected() -> ApiError {
    ApiError::refused("this workspace is not connected to a server")
}

fn failed(trouble: Trouble) -> ApiError {
    match trouble {
        Trouble::Changed => ApiError::refused("a file changed while syncing, try again"),
        Trouble::Failed(message) => ApiError::refused(message),
    }
}

impl Session {
    pub fn new(workspace: String) -> Self {
        Self {
            workspace,
            core: Mutex::default(),
            round: tokio::sync::Mutex::default(),
            wake: Notify::new(),
            local: Notify::new(),
            status: Mutex::default(),
            undo: Mutex::default(),
            closed: AtomicBool::new(false),
            telling: AtomicBool::new(false),
            told: Mutex::default(),
        }
    }

    pub fn status(&self) -> Status {
        lock(&self.status).clone()
    }

    pub fn set_status(&self, change: impl FnOnce(&mut Status)) {
        change(&mut lock(&self.status));
    }

    /// Thôi đồng bộ hẳn. Về tới nơi thì không còn lượt ghi nào đang chạy hay sắp chạy.
    pub fn close(&self) {
        self.closed.store(true, Ordering::Relaxed);
        self.wake.notify_one();
        drop(lock(&self.core));
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Relaxed)
    }

    /// Máy đồng bộ nếu đã mở, cho những việc không đụng file.
    pub fn with_open<T>(&self, work: impl FnOnce(&mut Engine) -> T) -> Option<T> {
        lock(&self.core).engine.as_mut().map(work)
    }

    /// Làm việc với máy đồng bộ trong lúc giữ khóa file của workspace.
    pub async fn with_engine<T: Send + 'static>(
        self: &std::sync::Arc<Self>,
        app: &App,
        space: &std::sync::Arc<Space>,
        work: impl FnOnce(&mut Engine, &mut AppDisk<'_>) -> Result<T, Trouble> + Send + 'static,
    ) -> Result<T, ApiError> {
        let (app, space, session) = (app.clone(), space.clone(), self.clone());
        let done = tokio::task::spawn_blocking(move || {
            let ctx = Ctx {
                app: app.clone(),
                space: Some(space.clone()),
                monitor: None,
            };
            let mut core = lock(&session.core);
            // Câu trả lời về sau lúc bỏ nối thì không được ghi gì nữa: workspace có khi đã nối với một
            // nơi khác.
            if session.is_closed() {
                return Err(not_connected());
            }
            let Core { engine, memory } = &mut *core;
            let done = space.edit_as(&app, Some(ChangeKind::Synced), |files| {
                let mut disk = AppDisk::new(&ctx, files, memory);
                Ok((|| {
                    if engine.is_none() {
                        *engine = Some(Engine::open(&mut disk)?);
                    }
                    let engine = engine.as_mut().ok_or(Trouble::Changed)?;
                    engine.clock(now());
                    let done = work(engine, &mut disk)?;
                    session.note(engine);
                    Ok(done)
                })())
            })?;
            done.map_err(failed)
        });
        done.await?
    }

    fn note(&self, engine: &Engine) {
        let state = engine.state();
        let open = state
            .questions
            .values()
            .filter(|asking| !asking.question.settled);
        let mut asking: Vec<String> = open.map(|asking| asking.question.item.clone()).collect();
        let questions = asking.len();
        asking.sort();
        asking.dedup();
        self.set_status(|status| {
            status.questions = u32::try_from(questions).unwrap_or(u32::MAX);
            status.held = u32::try_from(state.held.len() + state.refused.len()).unwrap_or(u32::MAX);
            status.asking = asking;
        });
    }

    /// Đang dừng vì nhiều phần tử biến mất: chúng về đủ rồi thì đi tiếp, về một phần thì chỉ còn hỏi
    /// về phần còn thiếu.
    pub async fn recheck_removals(
        self: &std::sync::Arc<Self>,
        app: &App,
        space: &std::sync::Arc<Space>,
    ) -> Result<(), ApiError> {
        if self.status().stopped != Some(StopReason::Removals) {
            return Ok(());
        }
        let missing = self
            .with_engine(app, space, |engine, disk| {
                use s1post_sync::Disk;
                let local = disk.snapshot()?;
                Ok(engine.recheck_removals(&local))
            })
            .await?;
        self.set_status(|status| {
            status.removals.retain(|one| missing.contains(&one.id));
            if missing.is_empty() {
                status.stopped = None;
            }
        });
        Ok(())
    }

    /// Đếm những thay đổi server chưa nhận, và những file không đọc được nên không biết đã đổi gì.
    pub async fn count_pending(
        self: &std::sync::Arc<Self>,
        app: &App,
        space: &std::sync::Arc<Space>,
    ) -> Result<(), ApiError> {
        let (pending, broken) = self
            .with_engine(app, space, |engine, disk| {
                use s1post_sync::Disk;
                let local = disk.snapshot()?;
                let state = engine.state();
                let unsent = state
                    .questions
                    .values()
                    .filter(|asking| asking.unsent)
                    .count();
                let is_listed = |id: &String| state.held.contains_key(id);
                let broken: Vec<String> = local
                    .iter()
                    .filter(|(id, node)| node.broken && !is_listed(id))
                    .map(|(id, _)| id.clone())
                    .collect();
                Ok((operations(state, &local).len() + unsent, broken))
            })
            .await?;
        self.set_status(|status| {
            status.pending = u32::try_from(pending).unwrap_or(u32::MAX);
            status.broken = broken;
        });
        Ok(())
    }
}

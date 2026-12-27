//! Đồng hồ: tới giờ thì chạy, lỡ giờ thì ghi lại. App giữ nó khi đang mở; không thì tiến trình nền gọi
//! [`App::tick`]. Chỉ nơi giữ `monitor.lock` mới chạy theo lịch.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::Duration,
};

use s1post_local::now;
use s1post_monitor::{Awake, keep_responsive};
use serde_json::json;
use tokio::{sync::Semaphore, task::JoinSet};

use super::{background, conditions::wall_clock, due::pass, locks};
use crate::{ApiError, App, AppEvent, space::lock};

/// Thức dậy ít nhất từng này một lần. Máy ngủ thì đồng hồ của tokio đứng, nên không hẹn xa.
const WAKE: Duration = Duration::from_secs(15);

/// Tiến trình khác đang giữ đồng hồ thì thử lại sau chừng này.
const RETRY: Duration = Duration::from_secs(2);

const AT_ONCE: usize = 4;

pub(crate) struct Clock {
    /// Khóa nói rằng tiến trình này đang giữ giờ.
    held: Mutex<Option<locks::Held>>,
    pub(super) at_once: Arc<Semaphore>,
    /// Monitor có lượt tới giờ trong lúc lượt trước còn chạy.
    pub(super) waited: Mutex<HashSet<(String, String)>>,
    /// Mốc giờ đã có lượt đang đợi mạng, đợi tới phần hay đang chạy.
    pub(super) pending: Mutex<HashMap<(String, String), i64>>,
    /// Chạy theo lịch dù đang tắt trên máy này, kèm mốc giờ cuối đã nhận.
    pub(super) extra: Mutex<HashMap<(String, String), i64>>,
    /// Chỉ chạy monitor của những workspace này. `None` là mọi workspace.
    pub(super) only: Mutex<Option<HashSet<String>>>,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            held: Mutex::default(),
            at_once: Arc::new(Semaphore::new(AT_ONCE)),
            waited: Mutex::default(),
            pending: Mutex::default(),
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
        let called = now();
        // Không đo bằng đồng hồ đơn điệu: tiến trình này có thể sống qua một giấc ngủ của máy.
        let started = wall_clock(self);
        let mut running = JoinSet::new();
        loop {
            let now_at = at.saturating_add((wall_clock(self) - started).max(0));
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
            // Vừa tắt chạy nền thì lượt đang dở làm nốt, không mở lượt mới: crontab và systemd không
            // dừng được tiến trình chúng đã gọi.
            if background::turned_off_since(self, called)? {
                while running.join_next().await.is_some() {}
                return Ok(());
            }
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
                        app.diary()
                            .note(&format!("monitor: {}", crate::diary::scrub(&error.message)));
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
    // Mốc tới ngay trong lúc đang xét thì đã nằm trước `now`.
    let until = next.map(|next| u64::try_from(next - now).unwrap_or_default());
    until
        .map_or(WAKE, |left| Duration::from_millis(left + 20))
        .min(WAKE)
}

//! Một workspace đang mở.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
    time::Duration,
};

use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use s1post_cookies::Jar;
use s1post_runner::{FileAccess, Runner, RunnerConfig};
use s1post_store::{Change, StoreError, Workspace};
use tokio::sync::Notify;

use crate::{ApiError, App, AppEvent, domain::import, network};

/// Git và trình soạn thảo ghi nhiều file liền nhau, nên đợi yên một lúc rồi mới đọc lại một lần.
pub(crate) const SETTLE: Duration = Duration::from_millis(200);

pub(crate) type Watcher = Debouncer<RecommendedWatcher, RecommendedCache>;

pub(crate) struct Space {
    pub id: String,
    pub root: PathBuf,
    pub jar: Arc<Jar>,
    /// Giữ trong lúc chép kho cookie xuống đĩa, để hai việc xong cùng lúc không ghi bản cũ đè lên
    /// bản mới.
    saving_cookies: Mutex<()>,
    files: Mutex<Workspace>,
    /// Giữ lại giữa các lần gửi để dùng lại kết nối.
    runner: Mutex<Option<Runner>>,
    /// Các lần gửi đang chạy, để hủy được.
    active: Mutex<HashMap<String, Arc<Notify>>>,
    watcher: Mutex<Option<Watcher>>,
    /// Nghe các file `.env` mà environment lấy giá trị từ đó. Chúng thường nằm ngoài workspace.
    env_files: Mutex<Option<Watcher>>,
}

impl Space {
    pub fn open(app: &App, files: Workspace) -> Result<Arc<Self>, ApiError> {
        let id = files.manifest().id.clone();
        let jar = match app.db().cookies(&id)? {
            // Kho cookie hỏng thì bắt đầu lại với kho trống, còn hơn không mở được workspace.
            Some(text) => Jar::from_json(&text).unwrap_or_default(),
            None => Jar::new(),
        };
        let space = Arc::new(Self {
            id,
            root: files.root().to_owned(),
            jar: Arc::new(jar),
            saving_cookies: Mutex::default(),
            files: Mutex::new(files),
            runner: Mutex::default(),
            active: Mutex::default(),
            watcher: Mutex::default(),
            env_files: Mutex::default(),
        });
        space.watch(app);
        import::watch(app, &space);
        Ok(space)
    }

    /// Làm việc với file rồi báo những gì đã đổi, kể cả khi việc đó hỏng giữa chừng.
    pub fn edit<T>(
        &self,
        app: &App,
        work: impl FnOnce(&mut Workspace) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut files = lock(&self.files);
        let result = work(&mut files);
        let change = files.take_change();
        drop(files);
        self.report(app, change);
        result
    }

    fn report(&self, app: &App, change: Change) {
        if change.is_empty() {
            return;
        }
        let event = AppEvent::ItemsChanged {
            added: change.added,
            changed: change.changed,
            removed: change.removed,
            moved: change.moved,
        };
        app.emit(Some(self.id.clone()), event);
    }

    /// Theo dõi thư mục để thấy ngay những gì sửa từ bên ngoài. Không theo dõi được thì workspace
    /// vẫn dùng bình thường; người dùng tự bấm tải lại.
    fn watch(self: &Arc<Self>, app: &App) {
        let space: Weak<Self> = Arc::downgrade(self);
        let app = app.downgrade();
        let heard = move |result: DebounceEventResult| {
            let (Some(space), Some(app), Ok(events)) = (space.upgrade(), app.upgrade(), result)
            else {
                return;
            };
            let ours = |path: &PathBuf| !is_hidden(path, &space.root);
            if events.iter().any(|event| event.paths.iter().any(ours)) {
                let _ = space.edit(&app, Workspace::reload);
            }
        };
        let Ok(mut watcher) = new_debouncer(SETTLE, None, heard) else {
            return;
        };
        if watcher.watch(&self.root, RecursiveMode::Recursive).is_ok() {
            *lock(&self.watcher) = Some(watcher);
        }
    }

    pub fn watch_env_files(&self, watcher: Option<Watcher>) {
        *lock(&self.env_files) = watcher;
    }

    pub fn runner(&self, app: &App) -> Result<Runner, ApiError> {
        let mut kept = lock(&self.runner);
        if let Some(runner) = &*kept {
            return Ok(runner.clone());
        }
        let settings = app.settings();
        let mut files = FileAccess::new(&self.root);
        files.allow_outside = settings.files.allow_outside;
        let mut config = RunnerConfig::new(files);
        config.client = network::client(app, &settings)?;
        config.jar = self.jar.clone();
        config.request_id_header =
            Some(settings.request_id_header.clone()).filter(|name| !name.is_empty());
        config.max_body = match settings.max_response_mb {
            0 => None,
            megabytes => Some(u64::from(megabytes) * 1024 * 1024),
        };
        let runner = Runner::new(config)?;
        *kept = Some(runner.clone());
        Ok(runner)
    }

    /// Lần gửi sau dựng lại theo cài đặt mới. Những lần đang gửi không bị ảnh hưởng.
    pub fn forget_runner(&self) {
        *lock(&self.runner) = None;
    }

    /// Đăng ký một việc hủy được. Việc xong thì phải gọi [`Space::finish`].
    pub fn begin(&self, id: &str) -> Arc<Notify> {
        let stop = Arc::new(Notify::new());
        lock(&self.active).insert(id.to_owned(), stop.clone());
        stop
    }

    pub fn finish(&self, id: &str) {
        lock(&self.active).remove(id);
    }

    /// `false` khi việc đó đã xong từ trước.
    pub fn cancel(&self, id: &str) -> bool {
        let stop = lock(&self.active).remove(id);
        stop.inspect(|stop| stop.notify_one()).is_some()
    }

    pub fn save_cookies(&self, app: &App) -> Result<(), ApiError> {
        let saving = lock(&self.saving_cookies);
        app.db().save_cookies(&self.id, &self.jar.to_json())?;
        drop(saving);
        app.emit(Some(self.id.clone()), AppEvent::CookiesChanged);
        Ok(())
    }
}

/// File trong `.git` đổi liên tục mà không liên quan tới workspace.
fn is_hidden(path: &Path, root: &Path) -> bool {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .any(|part| part.as_os_str().to_string_lossy().starts_with('.'))
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

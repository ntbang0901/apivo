//! Một workspace đang mở.

use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, Weak,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use s1post_cookies::Jar;
use s1post_local::ChangeKind;
use s1post_runner::{AwsSource, FileAccess, Runner, RunnerConfig, Tokens};
use s1post_store::{Change, SHARED_DIRS, SHARED_FILE, StoreError, Workspace};
use tokio::sync::Notify;

use crate::{
    ApiError, App, AppEvent,
    domain::{
        change::record::{self, Shadow},
        import,
        login::Logins,
        rename::Renames,
        request::latest::Latest,
        socket::Sessions,
        token::SpaceTokens,
    },
    live::Logs,
    network,
};

/// Git và trình soạn thảo ghi nhiều file liền nhau, nên đợi yên một lúc rồi mới đọc lại một lần.
pub(crate) const SETTLE: Duration = Duration::from_millis(200);

pub(crate) type Watcher = Debouncer<RecommendedWatcher, RecommendedCache>;

pub(crate) struct Space {
    pub id: String,
    pub root: PathBuf,
    jar: Arc<Jar>,
    /// Sống lâu hơn `runner`, để hai lần gửi quanh lúc đổi cài đặt vẫn chờ nhau khi làm mới token.
    tokens: Arc<Tokens>,
    pub logins: Logins,
    pub sockets: Sessions,
    /// Tin của các kết nối đang mở.
    pub logs: Logs,
    pub latest: Latest,
    pub renames: Renames,
    /// Chữ trong kho của máy ở lần đọc hay ghi cuối: mốc để biết ai đã đổi gì từ đó. Giữ khóa cả
    /// trong lúc chép xuống đĩa, để hai việc xong cùng lúc không ghi bản cũ đè lên bản mới.
    kept_cookies: Mutex<String>,
    files: Mutex<Workspace>,
    /// Bản gần nhất của từng phần tử, để ghi lịch sử thay đổi.
    shadow: Mutex<Shadow>,
    /// Giữ lại giữa các lần gửi để dùng lại kết nối.
    runner: Mutex<Option<Runner>>,
    /// Các lần gửi đang chạy, để hủy được.
    active: Mutex<HashMap<String, Arc<Notify>>>,
    watcher: Mutex<Option<Watcher>>,
    /// Nghe các file `.env` mà environment lấy giá trị từ đó. Chúng thường nằm ngoài workspace.
    env_files: Mutex<Option<Watcher>>,
    /// Số lần đã mở. Tải lại trang tính thêm một lần, nên số này có thể nhiều hơn số cửa sổ thật.
    users: AtomicUsize,
    /// Thư mục không còn ở chỗ cũ.
    lost: AtomicBool,
}

impl Space {
    /// `id` là khóa của dữ liệu trên máy này, có thể khác ID trong file.
    pub fn open(app: &App, id: String, files: Workspace) -> Result<Arc<Self>, ApiError> {
        let space = Self::quiet(app, id, files)?;
        space.watch(app);
        import::watch(app, &space);
        Ok(space)
    }

    /// Như [`Space::open`] nhưng không nghe những gì đổi từ bên ngoài, dành cho một việc rồi bỏ.
    pub fn quiet(app: &App, id: String, files: Workspace) -> Result<Arc<Self>, ApiError> {
        let kept = app.db().cookies(&id)?.unwrap_or_default();
        let jar = read_jar(&kept);
        record::prune(app, &id)?;
        Ok(Arc::new(Self {
            tokens: Arc::new(Tokens::new(SpaceTokens::new(app, &id))),
            logins: Logins::default(),
            sockets: Sessions::default(),
            logs: Logs::default(),
            id,
            root: files.root().to_owned(),
            jar: Arc::new(jar),
            latest: Latest::default(),
            renames: Renames::default(),
            kept_cookies: Mutex::new(kept),
            shadow: Mutex::new(Shadow::of(&files)),
            files: Mutex::new(files),
            runner: Mutex::default(),
            active: Mutex::default(),
            watcher: Mutex::default(),
            env_files: Mutex::default(),
            users: AtomicUsize::new(0),
            lost: AtomicBool::new(false),
        }))
    }

    /// Làm việc với file rồi báo những gì đã đổi, kể cả khi việc đó hỏng giữa chừng.
    pub fn edit<T>(
        &self,
        app: &App,
        work: impl FnOnce(&mut Workspace) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        self.edit_as(app, None, work)
    }

    /// Như [`Space::edit`], và ghi vào lịch sử rằng những thay đổi này là do `reason`.
    pub fn edit_as<T>(
        &self,
        app: &App,
        reason: Option<ChangeKind>,
        work: impl FnOnce(&mut Workspace) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut files = lock(&self.files);
        if let Some(now) = self.replacement(app) {
            drop(files);
            return now.edit_as(app, reason, work);
        }
        // Thư mục đã dời đi mà vẫn đọc thì cây thành trống, còn ghi thì dựng lại một thư mục ma ở
        // chỗ cũ.
        let was_lost = self.lost.load(Ordering::Relaxed);
        if !self.is_here(app) {
            return Err(StoreError::Refused(format!(
                "cannot find the directory {}. It was moved, renamed or deleted",
                self.root.display()
            )));
        }
        let result = if was_lost {
            files.reload().and_then(|_| work(&mut files))
        } else {
            work(&mut files)
        };
        let change = files.take_change();
        if !change.is_empty() {
            // Còn giữ `files` nên các bản được ghi đúng thứ tự đã xảy ra.
            let versions = lock(&self.shadow).follow(&files, &change, reason);
            record::save(app, &self.id, &versions);
        }
        drop(files);
        self.report(app, change);
        result
    }

    /// Chỗ mới của workspace này, khi thư mục đã được chuyển đi trong lúc một lần gửi còn đang chạy.
    fn replacement(&self, app: &App) -> Option<Arc<Self>> {
        app.space(&self.id).filter(|now| now.root != self.root)
    }

    /// Mất hay thấy lại thì báo cho các cửa sổ đúng một lần.
    fn is_here(&self, app: &App) -> bool {
        let here = Workspace::is_workspace(&self.root);
        if self.lost.swap(!here, Ordering::Relaxed) == here {
            let event = if here {
                AppEvent::WorkspaceChanged
            } else {
                AppEvent::WorkspaceLost
            };
            app.emit(Some(self.id.clone()), event);
        }
        here
    }

    /// Giữ yên file trong lúc làm việc với cả thư mục, ví dụ chuyển nó đi.
    pub fn hold<T>(&self, work: impl FnOnce() -> T) -> T {
        let _files = lock(&self.files);
        work()
    }

    /// Như [`Space::hold`], cho việc dời thư mục đi. Bộ theo dõi file có thể nghe thấy trước khi chỗ
    /// mới được mở, và lúc đó báo mất thư mục là báo nhầm.
    pub fn move_away(&self, work: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        self.hold(|| {
            work()?;
            self.lost.store(true, Ordering::Relaxed);
            Ok(())
        })
    }

    pub fn join(&self) {
        self.users.fetch_add(1, Ordering::Relaxed);
    }

    /// `true` khi không còn ai dùng.
    pub fn leave(&self) -> bool {
        let one_less = |users: usize| Some(users.saturating_sub(1));
        let relaxed = Ordering::Relaxed;
        self.users
            .fetch_update(relaxed, relaxed, one_less)
            .is_ok_and(|before| before <= 1)
    }

    pub fn is_unused(&self) -> bool {
        self.users.load(Ordering::Relaxed) == 0
    }

    /// Thay chỗ cho workspace cũ, vốn đang mở ở chừng đó cửa sổ.
    pub fn take_over(&self, old: &Self) {
        let users = old.users.load(Ordering::Relaxed);
        self.users.store(users, Ordering::Relaxed);
    }

    fn report(&self, app: &App, change: Change) {
        if change.monitors {
            app.emit(Some(self.id.clone()), AppEvent::MonitorsChanged);
            app.sync().changed(&self.id);
        }
        let monitors_only = Change {
            monitors: change.monitors,
            ..Change::default()
        };
        if change == monitors_only {
            return;
        }
        let event = AppEvent::ItemsChanged {
            added: change.added,
            changed: change.changed,
            removed: change.removed,
            moved: change.moved,
        };
        app.emit(Some(self.id.clone()), event);
        app.sync().changed(&self.id);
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
            // File dữ liệu của dataset không nằm trong cây, nên phải báo riêng.
            let is_data = |path: &PathBuf| {
                let inside = path.strip_prefix(&space.root).ok();
                inside.is_some_and(|path| {
                    path.starts_with("datasets") && path.components().count() > 2
                })
            };
            let changed = || events.iter().filter(|event| !event.kind.is_access());
            if changed().flat_map(|event| &event.paths).any(is_data) {
                app.emit(Some(space.id.clone()), AppEvent::DataFilesChanged);
            }
            // File dùng chung cũng không nằm trong cây, mà đồng bộ vẫn phải gửi nó đi.
            let is_shared = |path: &PathBuf| {
                let inside = path.strip_prefix(&space.root).ok();
                inside.is_some_and(|path| {
                    path == SHARED_FILE || SHARED_DIRS.iter().any(|dir| path.starts_with(dir))
                })
            };
            if changed().flat_map(|event| &event.paths).any(is_shared) {
                app.sync().changed(&space.id);
            }
            if events.iter().any(|event| event.paths.iter().any(ours)) {
                let manifest = space.edit(&app, |files| {
                    files.reload()?;
                    files.reload_manifest()
                });
                if manifest.unwrap_or(false) {
                    app.emit(Some(space.id.clone()), AppEvent::WorkspaceChanged);
                    app.emit(None, AppEvent::WorkspacesChanged);
                }
            }
        };
        let Ok(mut watcher) = new_debouncer(SETTLE, None, heard) else {
            return;
        };
        if watcher.watch(&self.root, RecursiveMode::Recursive).is_ok() {
            *lock(&self.watcher) = Some(watcher);
        }
    }

    /// Có đang nghe thư mục để đọc lại khi nó đổi từ bên ngoài không.
    pub fn is_watched(&self) -> bool {
        lock(&self.watcher).is_some()
    }

    pub fn watch_env_files(&self, watcher: Option<Watcher>) {
        *lock(&self.env_files) = watcher;
    }

    pub fn runner(&self, app: &App) -> Result<Runner, ApiError> {
        self.cookies(app)?;
        let mut kept = lock(&self.runner);
        if let Some(runner) = &*kept {
            return Ok(runner.clone());
        }
        let runner = self.runner_with(app, self.jar.clone())?;
        *kept = Some(runner.clone());
        Ok(runner)
    }

    /// Dùng kho cookie này thay cho kho của workspace.
    pub fn runner_with(&self, app: &App, jar: Arc<Jar>) -> Result<Runner, ApiError> {
        let settings = app.settings();
        let mut files = FileAccess::new(&self.root);
        files.allow_outside = settings.files.allow_outside;
        let mut config = RunnerConfig::new(files);
        config.client = network::client(app, &settings)?;
        config.jar = jar;
        config.tokens = self.tokens.clone();
        config.aws = app.aws().map(|directory| AwsSource {
            directory,
            profile: None,
        });
        config.request_id_header =
            Some(settings.request_id_header.clone()).filter(|name| !name.is_empty());
        config.max_body = match settings.max_response_mb {
            0 => None,
            megabytes => Some(u64::from(megabytes) * 1024 * 1024),
        };
        Ok(Runner::new(config)?)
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

    /// Kho cookie, đã gồm cả những gì chương trình khác (`s1post send`) ghi vào từ lần trước.
    pub fn cookies(&self, app: &App) -> Result<&Arc<Jar>, ApiError> {
        self.take_in(app, &mut lock(&self.kept_cookies))?;
        Ok(&self.jar)
    }

    fn take_in(&self, app: &App, seen: &mut String) -> Result<(), ApiError> {
        let kept = app.db().cookies(&self.id)?.unwrap_or_default();
        if kept != *seen {
            self.jar.rebase(&read_jar(seen), &read_jar(&kept));
            *seen = kept;
        }
        Ok(())
    }

    pub fn save_cookies(&self, app: &App) -> Result<(), ApiError> {
        let mut seen = lock(&self.kept_cookies);
        self.take_in(app, &mut seen)?;
        let jar = self.jar.to_json();
        app.db().save_cookies(&self.id, &jar)?;
        *seen = jar.to_string();
        drop(seen);
        app.emit(Some(self.id.clone()), AppEvent::CookiesChanged);
        Ok(())
    }
}

/// Kho cookie hỏng thì bắt đầu lại với kho trống, còn hơn không mở được workspace.
fn read_jar(kept: &str) -> Jar {
    Jar::from_json(kept).unwrap_or_default()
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

#[cfg(test)]
mod tests;

//! An open workspace.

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

use apivo_cookies::Jar;
use apivo_local::ChangeKind;
use apivo_runner::{AwsSource, FileAccess, Runner, RunnerConfig, Tokens};
use apivo_store::{Change, EARLIER_SHARED_FILE, SHARED_DIRS, SHARED_FILE, StoreError, Workspace};
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use tokio::sync::Notify;

use crate::{
    ApiError, App, AppEvent,
    domain::{
        agent::{self, Changed},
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

/// Git and editors write many files at once, so wait for quiet and reread once.
pub(crate) const SETTLE: Duration = Duration::from_millis(200);

pub(crate) type Watcher = Debouncer<RecommendedWatcher, RecommendedCache>;

pub(crate) struct Space {
    pub id: String,
    pub root: PathBuf,
    jar: Arc<Jar>,
    /// Outlives `runner`, so two sends around a settings change still wait for each other when
    /// refreshing a token.
    tokens: Arc<Tokens>,
    pub logins: Logins,
    pub sockets: Sessions,
    /// Messages of open connections.
    pub logs: Logs,
    pub latest: Latest,
    pub renames: Renames,
    /// The text in the machine store at the last read or write: the reference for who changed what
    /// since. Locked while writing to disk too, so two jobs finishing together do not write old
    /// over new.
    kept_cookies: Mutex<String>,
    files: Mutex<Workspace>,
    /// The latest version of each item, to record change history.
    shadow: Mutex<Shadow>,
    /// Kept between sends to reuse connections.
    runner: Mutex<Option<Runner>>,
    /// Sends in progress, so they can be canceled.
    active: Mutex<HashMap<String, Arc<Notify>>>,
    watcher: Mutex<Option<Watcher>>,
    /// Watches `.env` files environments take values from. They are often outside the workspace.
    env_files: Mutex<Option<Watcher>>,
    /// Times opened. Reloading a page counts again, so this may exceed the real windows.
    users: AtomicUsize,
    /// The directory is no longer where it was.
    lost: AtomicBool,
}

impl Space {
    /// `id` is the data key on this machine, which may differ from the ID in the file.
    pub fn open(app: &App, id: String, files: Workspace) -> Result<Arc<Self>, ApiError> {
        let space = Self::quiet(app, id, files)?;
        space.watch(app);
        import::watch(app, &space);
        Ok(space)
    }

    /// Like [`Space::open`] but not watching outside changes, for one job and then dropped.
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

    /// Works with files and reports what changed, also when the work fails midway.
    pub fn edit<T>(
        &self,
        app: &App,
        work: impl FnOnce(&mut Workspace) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        self.edit_as(app, None, work)
    }

    /// Like [`Space::edit`], and records in history that these changes are due to `reason`.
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
        // Reading a moved directory empties the tree, and writing would recreate a ghost directory
        // at the old place.
        let was_lost = self.lost.load(Ordering::Relaxed);
        if !self.is_here(app) {
            return Err(StoreError::Refused(format!(
                "cannot find the folder {}. It was moved, renamed or deleted",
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
            // `files` is still held so versions are recorded in the order they happened.
            let mut shadow = lock(&self.shadow);
            let changed = change.changed.iter().filter_map(|id| {
                Some(Changed {
                    id,
                    old: Some(shadow.last(id)?),
                    new: files.get(id).ok()?.written(),
                })
            });
            agent::follow_scripts(app, &self.id, changed);
            let versions = shadow.follow(&files, &change, reason);
            drop(shadow);
            record::save(app, &self.id, &versions);
        }
        drop(files);
        self.report(app, change);
        result
    }

    /// The new place of this workspace, when the directory moved while a send was running.
    fn replacement(&self, app: &App) -> Option<Arc<Self>> {
        app.space(&self.id).filter(|now| now.root != self.root)
    }

    /// Tells windows exactly once when it is lost or found again.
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

    /// Keeps files still while working with the whole directory, such as moving it.
    pub fn hold<T>(&self, work: impl FnOnce() -> T) -> T {
        let _files = lock(&self.files);
        work()
    }

    /// Like [`Space::hold`], for moving the directory. The file watcher may notice before the new
    /// place opens, and reporting it missing then would be wrong.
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

    /// `true` when nobody uses it any more.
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

    /// Replaces the old workspace, open in that many windows.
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

    /// Watches the directory to see outside changes at once. If watching fails the workspace still
    /// works; the user reloads by hand.
    fn watch(self: &Arc<Self>, app: &App) {
        let space: Weak<Self> = Arc::downgrade(self);
        let app = app.downgrade();
        let heard = move |result: DebounceEventResult| {
            let (Some(space), Some(app), Ok(events)) = (space.upgrade(), app.upgrade(), result)
            else {
                return;
            };
            let ours = |path: &PathBuf| !is_hidden(path, &space.root);
            // Dataset data files are not in the tree, so report them separately.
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
            // Shared files are not in the tree either, but sync must still send them.
            let is_shared = |path: &PathBuf| {
                let inside = path.strip_prefix(&space.root).ok();
                inside.is_some_and(|path| {
                    path == SHARED_FILE
                        || path == EARLIER_SHARED_FILE
                        || SHARED_DIRS.iter().any(|dir| path.starts_with(dir))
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

    /// Whether the directory is watched to reload on outside changes.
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

    /// Use this cookie jar instead of the workspace's.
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

    /// The next send rebuilds with the new settings. Sends in progress are unaffected.
    pub fn forget_runner(&self) {
        *lock(&self.runner) = None;
    }

    /// Registers a cancellable job. When done it must call [`Space::finish`].
    pub fn begin(&self, id: &str) -> Arc<Notify> {
        let stop = Arc::new(Notify::new());
        lock(&self.active).insert(id.to_owned(), stop.clone());
        stop
    }

    pub fn finish(&self, id: &str) {
        lock(&self.active).remove(id);
    }

    /// `false` when the job had already finished.
    pub fn cancel(&self, id: &str) -> bool {
        let stop = lock(&self.active).remove(id);
        stop.inspect(|stop| stop.notify_one()).is_some()
    }

    /// The cookie jar, including what other programs (`apivo send`) wrote since last time.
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

/// A broken cookie jar starts over empty, which beats not opening the workspace.
fn read_jar(kept: &str) -> Jar {
    Jar::from_json(kept).unwrap_or_default()
}

/// Files in `.git` change constantly and are unrelated to the workspace.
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

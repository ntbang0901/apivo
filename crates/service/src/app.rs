use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, PoisonError, RwLock, Weak},
    time::Duration,
};

use apivo_local::{Db, DbError, Key, KeySource, home};
use serde_json::{Map, Value};
use tokio::sync::broadcast;

use crate::{
    ApiError, AppEvent, AppSettings, Blob, Diary, Envelope, ErrorCode, Events, Language,
    ctx::Ctx,
    diary::scrub,
    domain::{
        self, agent,
        asks::Asks,
        chat,
        console::Console,
        dataset::Datasets,
        import::Imports,
        keystore::Keystores,
        mock::Mocks,
        monitor::{Clock, Conditions, background},
        response::Responses,
        run::Runs,
        scan::ScanState,
        spec::Specs,
        terminal::{Shell, Terminals},
        vault::Vaults,
        workspace::{Clones, real},
    },
    route::Route,
    space::Space,
    visualizer::Pages,
};

/// In tests, deleted things go to this directory instead of the machine's real trash.
const TRASH: &str = "APIVO_TRASH";
/// In tests, a value from an external store counts as stale after this many milliseconds.
const STALE: &str = "APIVO_KEYSTORE_STALE_MS";
/// In tests, an agent's call answers `running` or `waiting_for_user` after this many milliseconds.
const AGENT_WAIT: &str = "APIVO_AGENT_WAIT_MS";
/// Events kept for a slow listener before it has to reread from the start.
const EVENTS: usize = 4096;

pub struct Options {
    /// Where the app keeps this machine's own data.
    pub data_dir: PathBuf,
    /// Where the key that encrypts secret values is kept.
    pub key: Arc<dyn KeySource>,
    pub shell: Shell,
    /// The program that runs as the `apivo` command when called by that name. `None` when this
    /// build ships no command.
    pub program: Option<PathBuf>,
    /// Places the `apivo` command can be put for the user's terminal, preferred first. Empty means
    /// installing is not offered.
    pub bin_dirs: Vec<PathBuf>,
}

/// The core of the app. Clones share one set of data.
#[derive(Clone)]
pub struct App(Arc<Inner>);

/// For things the app holds, so the two do not keep each other alive forever.
#[derive(Clone)]
pub(crate) struct WeakApp(Weak<Inner>);

impl WeakApp {
    pub fn upgrade(&self) -> Option<App> {
        self.0.upgrade().map(App)
    }
}

struct Inner {
    data_dir: PathBuf,
    diary: Diary,
    db: Db,
    routes: HashMap<&'static str, Route>,
    spaces: Mutex<HashMap<String, Arc<Space>>>,
    settings: RwLock<Arc<AppSettings>>,
    events: broadcast::Sender<Envelope>,
    responses: Responses,
    pages: Pages,
    console: Console,
    shell: Shell,
    program: Option<PathBuf>,
    bin_dirs: Vec<PathBuf>,
    terminals: Terminals,
    mocks: Mocks,
    imports: Imports,
    specs: Specs,
    clones: Clones,
    /// Held while creating or moving the scratch space, so two windows do not make two or move it
    /// twice.
    scratch: tokio::sync::Mutex<()>,
    vault: Vaults,
    runs: Runs,
    datasets: Datasets,
    asks: Asks,
    agents: agent::Hub,
    chats: chat::Hub,
    sync: domain::sync::Hub,
    /// One backup copy at a time.
    copying: tokio::sync::Mutex<()>,
    clock: Clock,
    /// Stands in for the operating system scheduler in tests.
    background: OnceLock<background::Fake>,
    /// Stands in for the machine's network and sleep in tests.
    conditions: OnceLock<Arc<Conditions>>,
    /// Port of the server for the first request, once opened.
    sample: tokio::sync::OnceCell<u16>,
    scan: ScanState,
    keystores: Keystores,
    /// Directory used instead of the operating system trash.
    trash: OnceLock<PathBuf>,
    /// Directory used instead of `~/.aws`.
    aws: OnceLock<PathBuf>,
    /// Directory used instead of the home directory when looking for other apps' data.
    home: OnceLock<PathBuf>,
    /// File used instead of the user's git configuration.
    git_config: OnceLock<PathBuf>,
}

impl App {
    pub fn start(options: Options) -> Result<Self, ApiError> {
        let diary = Diary::new(&options.data_dir);
        let version = env!("CARGO_PKG_VERSION");
        let system = (std::env::consts::OS, std::env::consts::ARCH);
        diary.note(&format!("app opened {version}, {} {}", system.0, system.1));
        let app = Self::open(options, diary.clone(), Db::open_with).inspect_err(|error| {
            diary.note(&format!("could not open: {}", scrub(&error.message)));
        })?;
        app.datasets().sweep();
        app.purge_chats();
        Ok(app)
    }

    /// Opens beside an app that may be running, for the command line: purges nothing that app can
    /// still undo, and does not treat its runs as interrupted.
    pub fn start_beside(options: Options) -> Result<Self, ApiError> {
        let diary = Diary::new(&options.data_dir);
        Self::open(options, diary, Db::open_beside)
    }

    /// Opens the workspace in this directory to call its methods, without watching for changes.
    /// Returns the ID.
    pub async fn attach(&self, path: &Path) -> Result<String, ApiError> {
        let ctx = Ctx {
            space: None,
            app: self.clone(),
            monitor: None,
            agent: None,
        };
        let found = ctx.at(Some(path.display().to_string())).await?;
        let space = found.space()?.clone();
        let id = space.id.clone();
        // The caller keeps using it, so a finished run must not close it.
        space.join();
        self.add_space(space);
        Ok(id)
    }

    fn open(
        options: Options,
        diary: Diary,
        database: fn(&Path, Arc<dyn KeySource>) -> Result<Db, DbError>,
    ) -> Result<Self, ApiError> {
        home::make_private(&options.data_dir).map_err(|error| {
            let place = options.data_dir.display();
            ApiError::refused(format!("cannot use the data folder {place}: {error}"))
        })?;
        let db = database(&home::database_in(&options.data_dir), options.key)?;
        let settings = AppSettings::load(&db)?;
        let routes = domain::routes();
        let datasets = Datasets::new(&options.data_dir);
        let app = Self(Arc::new(Inner {
            db,
            data_dir: options.data_dir,
            diary,
            routes: routes
                .into_iter()
                .map(|route| (route.method, route))
                .collect(),
            spaces: Mutex::default(),
            settings: RwLock::new(Arc::new(settings)),
            events: broadcast::channel(EVENTS).0,
            responses: Responses::default(),
            pages: Pages::default(),
            console: Console::default(),
            shell: options.shell,
            program: options.program,
            bin_dirs: options.bin_dirs,
            terminals: Terminals::default(),
            mocks: Mocks::default(),
            imports: Imports::default(),
            specs: Specs::default(),
            clones: Clones::default(),
            scratch: tokio::sync::Mutex::default(),
            vault: Vaults::default(),
            runs: Runs::default(),
            datasets,
            asks: Asks::default(),
            agents: agent::Hub::default(),
            chats: chat::Hub::default(),
            sync: domain::sync::Hub::default(),
            copying: tokio::sync::Mutex::default(),
            clock: Clock::default(),
            background: background::Fake::from_env().map_or_else(OnceLock::new, OnceLock::from),
            conditions: OnceLock::new(),
            sample: tokio::sync::OnceCell::new(),
            scan: ScanState::default(),
            keystores: Keystores::default(),
            trash: std::env::var_os(TRASH)
                .map_or_else(OnceLock::new, |dir| OnceLock::from(PathBuf::from(dir))),
            aws: OnceLock::new(),
            home: OnceLock::new(),
            git_config: OnceLock::new(),
        }));
        if let Some(wait) = std::env::var(AGENT_WAIT)
            .ok()
            .and_then(|text| text.parse().ok())
        {
            app.use_agent_wait(Duration::from_millis(wait));
        }
        if let Some(age) = std::env::var(STALE).ok().and_then(|text| text.parse().ok()) {
            app.use_stale_after(Duration::from_millis(age));
        }
        Ok(app)
    }

    /// So tests need not wait as long as a real agent does. Only the first call counts.
    pub fn use_agent_wait(&self, wait: Duration) {
        let _ = self.agents().wait.set(wait);
    }

    /// So tests leave the real trash alone. Only the first call counts.
    pub fn use_trash(&self, dir: PathBuf) {
        let _ = self.0.trash.set(dir);
    }

    /// So tests do not read the real AWS keys. Only the first call counts.
    pub fn use_aws(&self, dir: PathBuf) {
        let _ = self.0.aws.set(dir);
    }

    /// So tests do not read the real git configuration. Only the first call counts.
    pub fn use_git_config(&self, file: PathBuf) {
        let _ = self.0.git_config.set(file);
    }

    pub(crate) fn git_config(&self) -> Option<PathBuf> {
        self.0.git_config.get().cloned()
    }

    /// The AWS CLI configuration directory.
    pub(crate) fn aws(&self) -> Option<PathBuf> {
        let own = self.0.aws.get().cloned();
        own.or_else(|| Some(std::env::home_dir()?.join(".aws")))
    }

    /// So tests do not read other apps' data. Only the first call counts.
    pub fn use_home(&self, dir: PathBuf) {
        let _ = self.0.home.set(dir);
    }

    /// The home directory; `true` means it was set explicitly and is not the user's.
    pub(crate) fn home(&self) -> Option<(PathBuf, bool)> {
        let given = self.0.home.get().map(|dir| (dir.clone(), true));
        given.or_else(|| Some((std::env::home_dir()?, false)))
    }

    /// Calls a method. `workspace` is the ID of the workspace open in the calling window.
    pub async fn call(
        &self,
        workspace: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<Value, ApiError> {
        let route = self
            .0
            .routes
            .get(method)
            .ok_or_else(|| ApiError::invalid(format!("there is no method {method}")))?;
        let ctx = Ctx {
            space: workspace.and_then(|id| self.space(id)),
            app: self.clone(),
            monitor: None,
            agent: None,
        };
        let result = route.call(ctx, params).await;
        if let Err(error) = &result
            && error.code == ErrorCode::Internal
        {
            let why = scrub(&error.message);
            self.diary().note(&format!("{method} failed: {why}"));
        }
        result
    }

    /// The user's language, for dialogs the page does not draw.
    pub fn language(&self) -> Language {
        self.settings().language
    }

    pub fn diary(&self) -> &Diary {
        &self.0.diary
    }

    pub fn events(&self) -> Events {
        Events(self.0.events.subscribe())
    }

    /// Content named like `response/<id>` or `visualizer/<id>`.
    pub fn blob(&self, name: &str) -> Option<Blob> {
        let response = || self.responses().blob(name);
        self.pages().blob(name).or_else(response)
    }

    pub(crate) fn pages(&self) -> &Pages {
        &self.0.pages
    }

    pub(crate) fn downgrade(&self) -> WeakApp {
        WeakApp(Arc::downgrade(&self.0))
    }

    pub(crate) fn copying(&self) -> &tokio::sync::Mutex<()> {
        &self.0.copying
    }

    pub(crate) fn emit(&self, workspace: Option<String>, event: AppEvent) {
        // Nothing happens when no window listens.
        let _ = self.0.events.send(Envelope { workspace, event });
    }

    /// Whether any window is listening to answer a question.
    pub(crate) fn is_heard(&self) -> bool {
        self.0.events.receiver_count() > 0
    }

    /// Whether any window has this workspace open. `None` means any window.
    pub(crate) fn is_watched(&self, workspace: Option<&str>) -> bool {
        let is_open = |id| self.space(id).is_some_and(|space| !space.is_unused());
        self.is_heard() && workspace.is_none_or(is_open)
    }

    pub(crate) fn db(&self) -> &Db {
        &self.0.db
    }

    pub(crate) fn data_dir(&self) -> &PathBuf {
        &self.0.data_dir
    }

    /// The key is requested only when needed, since the OS may show a permission prompt.
    pub(crate) fn key(&self) -> Result<&Key, ApiError> {
        Ok(self.db().key()?)
    }

    pub(crate) fn responses(&self) -> &Responses {
        &self.0.responses
    }

    pub(crate) fn console(&self) -> &Console {
        &self.0.console
    }

    pub(crate) fn shell(&self) -> &Shell {
        &self.0.shell
    }

    pub(crate) fn program(&self) -> Option<&PathBuf> {
        self.0.program.as_ref()
    }

    pub(crate) fn bin_dirs(&self) -> &[PathBuf] {
        &self.0.bin_dirs
    }

    pub(crate) fn terminals(&self) -> &Terminals {
        &self.0.terminals
    }

    pub(crate) fn mocks(&self) -> &Mocks {
        &self.0.mocks
    }

    pub(crate) fn imports(&self) -> &Imports {
        &self.0.imports
    }

    pub(crate) fn specs(&self) -> &Specs {
        &self.0.specs
    }

    pub(crate) fn clones(&self) -> &Clones {
        &self.0.clones
    }

    pub(crate) fn scratch(&self) -> &tokio::sync::Mutex<()> {
        &self.0.scratch
    }

    pub(crate) fn asks(&self) -> &Asks {
        &self.0.asks
    }

    pub(crate) fn agents(&self) -> &agent::Hub {
        &self.0.agents
    }

    pub(crate) fn chats(&self) -> &chat::Hub {
        &self.0.chats
    }

    /// Calls a method with a context already made, such as one carrying who is calling.
    pub(crate) async fn route(
        &self,
        ctx: Ctx,
        method: &str,
        params: Value,
    ) -> Result<Value, ApiError> {
        let route = self
            .0
            .routes
            .get(method)
            .ok_or_else(|| ApiError::invalid(format!("there is no method {method}")))?;
        route.call(ctx, params).await
    }

    /// The workspace open in a window, when exactly one is.
    pub(crate) fn only_open_workspace(&self) -> Option<String> {
        let open: Vec<String> = self
            .spaces()
            .values()
            .filter(|space| !space.is_unused())
            .map(|space| space.id.clone())
            .collect();
        match &open[..] {
            [one] => Some(one.clone()),
            _ => None,
        }
    }

    pub(crate) fn vault(&self) -> &Vaults {
        &self.0.vault
    }

    pub(crate) fn sync(&self) -> &domain::sync::Hub {
        &self.0.sync
    }

    pub(crate) fn sample(&self) -> &tokio::sync::OnceCell<u16> {
        &self.0.sample
    }

    pub(crate) fn runs(&self) -> &Runs {
        &self.0.runs
    }

    /// So tests do not call the real `launchctl`, `systemctl` or `crontab`: `dir` stands in for the
    /// home directory. Only the first call counts.
    pub fn use_background(&self, dir: PathBuf) {
        let _ = self.0.background.set(background::Fake {
            dir,
            confirm: Some(std::time::Duration::from_secs(1)),
        });
    }

    pub(crate) fn fake_background(&self) -> Option<&background::Fake> {
        self.0.background.get()
    }

    /// So tests can lose the network or put the machine to sleep. Only the first call counts.
    pub fn use_conditions(&self, conditions: Arc<Conditions>) {
        let _ = self.0.conditions.set(conditions);
    }

    pub(crate) fn conditions(&self) -> Option<&Conditions> {
        self.0.conditions.get().map(Arc::as_ref)
    }

    pub(crate) fn clock(&self) -> &Clock {
        &self.0.clock
    }

    pub(crate) fn scan(&self) -> &ScanState {
        &self.0.scan
    }

    pub(crate) fn keystores(&self) -> &Keystores {
        &self.0.keystores
    }

    pub(crate) fn datasets(&self) -> &Datasets {
        &self.0.datasets
    }

    pub(crate) fn trash(&self) -> Option<&PathBuf> {
        self.0.trash.get()
    }

    pub(crate) fn settings(&self) -> Arc<AppSettings> {
        self.0
            .settings
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Takes over what another process running on the same data has changed since.
    pub fn reread_settings(&self) -> Result<(), ApiError> {
        let settings = AppSettings::load(self.db())?;
        *self
            .0
            .settings
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Arc::new(settings);
        Ok(())
    }

    pub(crate) fn set_settings(&self, settings: AppSettings) -> Result<(), ApiError> {
        self.rewrite_settings(|_| Ok(settings))
    }

    /// Replaces the fields present in `change` and keeps the rest, including others of the same group.
    pub(crate) fn change_settings(&self, change: Map<String, Value>) -> Result<(), ApiError> {
        self.rewrite_settings(|now| {
            let mut merged = serde_json::to_value(now)?;
            if let Value::Object(fields) = &mut merged {
                crate::settings::merge(fields, change);
            }
            Ok(serde_json::from_value(merged)?)
        })
    }

    fn rewrite_settings(
        &self,
        next: impl FnOnce(&AppSettings) -> Result<AppSettings, ApiError>,
    ) -> Result<(), ApiError> {
        // Holds the lock from read to write, or two concurrent changes would lose one.
        let mut current = self
            .0
            .settings
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        let settings = next(&current)?.complete();
        settings.save(self.db())?;
        *current = Arc::new(settings);
        drop(current);
        for space in self.spaces().values() {
            space.forget_runner();
        }
        self.keystores().use_network(|| self.keystore_client());
        self.emit(None, AppEvent::SettingsChanged);
        self.agents().settings_changed.send_replace(());
        if !self.settings().agents.enabled {
            self.close_chats(None);
        }
        Ok(())
    }

    pub(crate) fn space(&self, id: &str) -> Option<Arc<Space>> {
        self.spaces().get(id).cloned()
    }

    /// The workspace open in this directory, whichever window opened it and by whatever path.
    pub(crate) fn space_at(&self, root: &Path) -> Option<Arc<Space>> {
        let root = real(root);
        // Asking the disk can be slow, so the lock is not held meanwhile.
        let spaces: Vec<Arc<Space>> = self.spaces().values().cloned().collect();
        spaces.into_iter().find(|space| real(&space.root) == root)
    }

    pub(crate) fn add_space(&self, space: Arc<Space>) {
        self.spaces().insert(space.id.clone(), space);
    }

    /// A window stops using a workspace. It stays open while other windows use it. A running
    /// collection keeps it too: opening a second copy would make two cookie jars overwrite each
    /// other.
    pub(crate) fn leave_space(&self, id: &str) {
        let left = {
            let mut spaces = self.spaces();
            let left = spaces.get(id).filter(|space| space.leave()).cloned();
            if left.is_some() && !self.runs().is_busy(id) {
                spaces.remove(id);
            }
            left
        };
        if let Some(space) = left {
            self.sync().left(id);
            space.sockets.close_all();
            self.terminals().close_workspace(id);
            self.mocks().stop_workspace(id);
            self.close_chats(Some(id));
        }
    }

    /// The run is over, so stop holding a workspace no window has open.
    pub(crate) fn finish_run(&self, run: i64, workspace: &str) {
        self.runs().finish(run);
        let mut spaces = self.spaces();
        let is_unused = spaces.get(workspace).is_some_and(|space| space.is_unused());
        if is_unused && !self.runs().is_busy(workspace) {
            spaces.remove(workspace);
        }
    }

    /// Closes it in every window.
    pub(crate) fn close_space(&self, id: &str) {
        let space = self.spaces().remove(id);
        if let Some(space) = space {
            space.sockets.close_all();
        }
        self.sync().left(id);
        self.terminals().close_workspace(id);
        self.mocks().stop_workspace(id);
        self.close_chats(Some(id));
    }

    fn spaces(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<Space>>> {
        self.0.spaces.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

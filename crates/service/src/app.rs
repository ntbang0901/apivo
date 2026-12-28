use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, PoisonError, RwLock, Weak},
    time::Duration,
};

use s1post_local::{DATABASE, Db, DbError, Key, KeySource};
use serde_json::{Map, Value};
use tokio::sync::broadcast;

use crate::{
    ApiError, AppEvent, AppSettings, Blob, Diary, Envelope, ErrorCode, Events, Language,
    ctx::Ctx,
    diary::scrub,
    domain::{
        self,
        asks::Asks,
        console::Console,
        dataset::Datasets,
        import::Imports,
        keystore::Keystores,
        mock::Mocks,
        monitor::{Clock, Conditions, background},
        response::Responses,
        run::Runs,
        scan::ScanState,
        terminal::{Shell, Terminals},
        vault::Vaults,
        workspace::{Clones, real},
    },
    route::Route,
    space::Space,
    visualizer::Pages,
};

/// Khi thử app thì thứ bị xóa vào thư mục này, không vào thùng rác thật của máy.
const TRASH: &str = "S1POST_TRASH";
/// Khi thử app thì giá trị từ kho ngoài được coi là cũ sau chừng này mili giây.
const STALE: &str = "S1POST_KEYSTORE_STALE_MS";
/// Số sự kiện chờ được giữ cho một nơi nghe chậm trước khi nó phải đọc lại từ đầu.
const EVENTS: usize = 4096;

pub struct Options {
    /// Nơi app giữ dữ liệu riêng của máy này.
    pub data_dir: PathBuf,
    /// Nơi cất khóa mã hóa các giá trị bí mật.
    pub key: Arc<dyn KeySource>,
    pub shell: Shell,
    /// Chương trình chạy như lệnh `s1post` khi được gọi bằng tên đó. `None` khi bản này không kèm
    /// lệnh.
    pub program: Option<PathBuf>,
    /// Những chỗ đặt được lệnh `s1post` cho terminal của người dùng, chỗ nên dùng đứng trước.
    /// Trống thì không mời cài.
    pub bin_dirs: Vec<PathBuf>,
}

/// Phần ruột của app. Bản sao dùng chung một dữ liệu.
#[derive(Clone)]
pub struct App(Arc<Inner>);

/// Dành cho thứ mà app giữ, để hai bên không giữ lẫn nhau mãi.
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
    clones: Clones,
    /// Giữ trong lúc tạo hoặc dời khu nháp, để hai cửa sổ không tạo hai khu hay dời nó hai lần.
    scratch: tokio::sync::Mutex<()>,
    vault: Vaults,
    runs: Runs,
    datasets: Datasets,
    asks: Asks,
    sync: domain::sync::Hub,
    clock: Clock,
    /// Đóng vai bộ lập lịch của hệ điều hành khi thử.
    background: OnceLock<background::Fake>,
    /// Đóng vai mạng và giấc ngủ của máy khi thử.
    conditions: OnceLock<Arc<Conditions>>,
    /// Cổng của server cho request đầu tiên, khi đã mở.
    sample: tokio::sync::OnceCell<u16>,
    scan: ScanState,
    keystores: Keystores,
    /// Thư mục dùng thay thùng rác của hệ điều hành.
    trash: OnceLock<PathBuf>,
    /// Thư mục dùng thay `~/.aws`.
    aws: OnceLock<PathBuf>,
    /// Thư mục dùng thay thư mục nhà khi tìm dữ liệu của app khác.
    home: OnceLock<PathBuf>,
    /// File dùng thay cấu hình git của người dùng.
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
        Ok(app)
    }

    /// Mở cạnh một app có thể đang chạy, cho dòng lệnh: không xóa hẳn những gì app kia còn hoàn tác
    /// được, cũng không coi lần chạy của nó là đã đứt.
    pub fn start_beside(options: Options) -> Result<Self, ApiError> {
        let diary = Diary::new(&options.data_dir);
        Self::open(options, diary, Db::open_beside)
    }

    /// Mở workspace ở thư mục này để gọi các phương thức của nó, không theo dõi thay đổi. Trả về ID.
    pub async fn attach(&self, path: &Path) -> Result<String, ApiError> {
        let ctx = Ctx {
            space: None,
            app: self.clone(),
            monitor: None,
        };
        let found = ctx.at(Some(path.display().to_string())).await?;
        let space = found.space()?.clone();
        let id = space.id.clone();
        // Người gọi còn dùng tiếp, nên một lần chạy xong không được đóng nó lại.
        space.join();
        self.add_space(space);
        Ok(id)
    }

    fn open(
        options: Options,
        diary: Diary,
        database: fn(&Path, Arc<dyn KeySource>) -> Result<Db, DbError>,
    ) -> Result<Self, ApiError> {
        prepare(&options.data_dir).map_err(|error| {
            let place = options.data_dir.display();
            ApiError::refused(format!("không dùng được thư mục dữ liệu {place}: {error}"))
        })?;
        let db = database(&options.data_dir.join(DATABASE), options.key)?;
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
            clones: Clones::default(),
            scratch: tokio::sync::Mutex::default(),
            vault: Vaults::default(),
            runs: Runs::default(),
            datasets,
            asks: Asks::default(),
            sync: domain::sync::Hub::default(),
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
        if let Some(age) = std::env::var(STALE).ok().and_then(|text| text.parse().ok()) {
            app.use_stale_after(Duration::from_millis(age));
        }
        Ok(app)
    }

    /// Để test không đụng tới thùng rác thật của máy. Chỉ có tác dụng ở lần gọi đầu.
    pub fn use_trash(&self, dir: PathBuf) {
        let _ = self.0.trash.set(dir);
    }

    /// Để test không đọc khóa AWS thật của máy. Chỉ có tác dụng ở lần gọi đầu.
    pub fn use_aws(&self, dir: PathBuf) {
        let _ = self.0.aws.set(dir);
    }

    /// Để test không đọc cấu hình git thật của máy. Chỉ có tác dụng ở lần gọi đầu.
    pub fn use_git_config(&self, file: PathBuf) {
        let _ = self.0.git_config.set(file);
    }

    pub(crate) fn git_config(&self) -> Option<PathBuf> {
        self.0.git_config.get().cloned()
    }

    /// Thư mục cấu hình của AWS CLI.
    pub(crate) fn aws(&self) -> Option<PathBuf> {
        let own = self.0.aws.get().cloned();
        own.or_else(|| Some(std::env::home_dir()?.join(".aws")))
    }

    /// Để test không đọc dữ liệu của app khác trên máy. Chỉ có tác dụng ở lần gọi đầu.
    pub fn use_home(&self, dir: PathBuf) {
        let _ = self.0.home.set(dir);
    }

    /// Thư mục nhà; `true` là thư mục được chỉ định, không phải của người dùng.
    pub(crate) fn home(&self) -> Option<(PathBuf, bool)> {
        let given = self.0.home.get().map(|dir| (dir.clone(), true));
        given.or_else(|| Some((std::env::home_dir()?, false)))
    }

    /// Gọi một phương thức. `workspace` là ID workspace mà cửa sổ gọi đang mở.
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
            .ok_or_else(|| ApiError::invalid(format!("không có phương thức {method}")))?;
        let ctx = Ctx {
            space: workspace.and_then(|id| self.space(id)),
            app: self.clone(),
            monitor: None,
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

    /// Ngôn ngữ người dùng chọn, cho những hộp thoại không do trang vẽ.
    pub fn language(&self) -> Language {
        self.settings().language
    }

    pub fn diary(&self) -> &Diary {
        &self.0.diary
    }

    pub fn events(&self) -> Events {
        Events(self.0.events.subscribe())
    }

    /// Nội dung có tên như `response/<id>` hoặc `visualizer/<id>`.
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

    pub(crate) fn emit(&self, workspace: Option<String>, event: AppEvent) {
        // Không có cửa sổ nào nghe thì thôi.
        let _ = self.0.events.send(Envelope { workspace, event });
    }

    /// Có cửa sổ nào đang nghe để trả lời câu hỏi không.
    pub(crate) fn is_heard(&self) -> bool {
        self.0.events.receiver_count() > 0
    }

    /// Có cửa sổ nào đang mở workspace này không. `None` là cửa sổ nào cũng được.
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

    /// Khóa chỉ được hỏi khi thật sự cần, vì hệ điều hành có thể hiện hộp thoại xin phép.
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

    pub(crate) fn clones(&self) -> &Clones {
        &self.0.clones
    }

    pub(crate) fn scratch(&self) -> &tokio::sync::Mutex<()> {
        &self.0.scratch
    }

    pub(crate) fn asks(&self) -> &Asks {
        &self.0.asks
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

    /// Để test không gọi `launchctl`, `systemctl` hay `crontab` thật: `dir` đóng vai thư mục nhà.
    /// Chỉ có tác dụng ở lần gọi đầu.
    pub fn use_background(&self, dir: PathBuf) {
        let _ = self.0.background.set(background::Fake {
            dir,
            confirm: Some(std::time::Duration::from_secs(1)),
        });
    }

    pub(crate) fn fake_background(&self) -> Option<&background::Fake> {
        self.0.background.get()
    }

    /// Để test thử lúc mất mạng hay máy ngủ. Chỉ có tác dụng ở lần gọi đầu.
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
        // Giữ khóa từ lúc đọc tới lúc ghi, không thì hai lần đổi cùng lúc làm mất một.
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
        Ok(())
    }

    pub(crate) fn space(&self, id: &str) -> Option<Arc<Space>> {
        self.spaces().get(id).cloned()
    }

    /// Workspace đang mở ở thư mục này, dù cửa sổ nào mở và gọi thư mục đó bằng đường nào.
    pub(crate) fn space_at(&self, root: &Path) -> Option<Arc<Space>> {
        let root = real(root);
        // Hỏi đĩa có thể lâu, nên không giữ khóa trong lúc đó.
        let spaces: Vec<Arc<Space>> = self.spaces().values().cloned().collect();
        spaces.into_iter().find(|space| real(&space.root) == root)
    }

    pub(crate) fn add_space(&self, space: Arc<Space>) {
        self.spaces().insert(space.id.clone(), space);
    }

    /// Một cửa sổ thôi dùng workspace. Cửa sổ khác còn đang mở nó thì nó vẫn mở. Collection đang chạy
    /// cũng giữ nó lại: mở thêm một bản nữa thì hai kho cookie sẽ ghi đè nhau.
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
        }
    }

    /// Lần chạy đã xong, nên thôi giữ workspace mà không cửa sổ nào còn mở.
    pub(crate) fn finish_run(&self, run: i64, workspace: &str) {
        self.runs().finish(run);
        let mut spaces = self.spaces();
        let is_unused = spaces.get(workspace).is_some_and(|space| space.is_unused());
        if is_unused && !self.runs().is_busy(workspace) {
            spaces.remove(workspace);
        }
    }

    /// Đóng ở mọi cửa sổ.
    pub(crate) fn close_space(&self, id: &str) {
        let space = self.spaces().remove(id);
        if let Some(space) = space {
            space.sockets.close_all();
        }
        self.sync().left(id);
        self.terminals().close_workspace(id);
        self.mocks().stop_workspace(id);
    }

    fn spaces(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<Space>>> {
        self.0.spaces.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Thư mục có cookie và lịch sử nên người dùng khác trên máy không được đọc.
fn prepare(dir: &PathBuf) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

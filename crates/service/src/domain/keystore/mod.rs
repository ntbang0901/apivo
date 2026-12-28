//! Kho bí mật ngoài: kết nối, đăng nhập, và lấy giá trị cho các mục liên kết trong két.

mod desk;
mod fetch;
mod flow;
mod link;
mod list;
mod look;
mod manage;
mod signin;
mod unattended;

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

use s1post_http::Client;
use s1post_keystore::{Environment, Keeper};

use crate::{
    ApiError, App, Shell, domain::command_line::search_path, network, route::Route, space::lock,
};

pub(crate) use desk::Desk;
pub use fetch::StaleSecret;
pub(crate) use fetch::{Outside, fetch, peek, warm};
pub(crate) use flow::SignInFlows;
pub(crate) use link::{describe_links, link_error};
pub use signin::KeystoreSignInView;
pub(crate) use unattended::{blocks_unattended, needs_screen, signed_out};

/// Câu lỗi khi không lấy được giá trị mở đầu bằng một trong hai chữ này, theo sau là tên kho. Giao diện
/// dựa vào đó để đưa nút sửa.
pub(crate) const FETCH_FAILED: &str = "could not get the value from store \"";
pub(crate) const SIGN_IN_NEEDED: &str = "not signed in to store \"";

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = list::routes();
    routes.extend(manage::routes());
    routes.extend(look::routes());
    routes.extend(signin::routes());
    routes.extend(link::routes());
    routes
}

/// Phần của kho ngoài chỉ sống trong bộ nhớ. Kết nối là của cả máy, nên nằm ở app chứ không ở workspace.
#[derive(Default)]
pub(crate) struct Keystores {
    keeper: OnceLock<Arc<Keeper>>,
    path: Arc<ProgramPath>,
    pub(crate) flows: SignInFlows,
    /// Lượt gần nhất bị lỗi của từng kết nối, và lúc nào.
    failed: Mutex<HashMap<String, (String, i64)>>,
    /// Tuổi thay cho [`fetch::STALE`] khi thử app.
    stale_after: OnceLock<Duration>,
}

/// Đường tìm lệnh đã hỏi shell một lần.
#[derive(Default)]
struct ProgramPath(Mutex<Option<Vec<PathBuf>>>);

impl ProgramPath {
    fn get(&self, shell: &Shell, again: bool) -> Vec<PathBuf> {
        let mut found = lock(&self.0);
        match &*found {
            Some(path) if !again => path.clone(),
            _ => {
                let path = search_path(shell);
                *found = Some(path.clone());
                path
            }
        }
    }
}

impl Keystores {
    fn note(&self, store: &str, problem: Option<&str>) {
        let mut failed = lock(&self.failed);
        match problem {
            Some(problem) => {
                failed.insert(store.to_owned(), (problem.to_owned(), s1post_local::now()));
            }
            None => {
                failed.remove(store);
            }
        }
    }

    fn failure(&self, store: &str) -> Option<(String, i64)> {
        lock(&self.failed).get(store).cloned()
    }

    /// Két vừa khóa.
    pub fn lock_up(&self) {
        if let Some(keeper) = self.keeper.get() {
            keeper.lock_up();
        }
    }

    pub fn forget(&self, store: Option<&str>) {
        if let Some(keeper) = self.keeper.get() {
            keeper.forget(store);
        }
    }

    /// Cài đặt mạng vừa đổi.
    pub fn use_network(&self, client: impl FnOnce() -> Result<Client, ApiError>) {
        if let Some(keeper) = self.keeper.get()
            && let Ok(client) = client()
        {
            keeper.set_client(client);
        }
    }
}

impl App {
    /// Để test không phải đợi giá trị cũ đi. Chỉ có tác dụng ở lần gọi đầu.
    pub fn use_stale_after(&self, age: Duration) {
        let _ = self.keystores().stale_after.set(age);
    }

    pub(crate) fn keystore_client(&self) -> Result<Client, ApiError> {
        let config = network::client(self, &self.settings())?;
        Client::new(config).map_err(|error| ApiError::refused(error.to_string()))
    }

    /// Bộ giữ giá trị của cả app, dựng ở lần đầu cần tới.
    pub(crate) fn keeper(&self) -> Result<Arc<Keeper>, ApiError> {
        let stores = self.keystores();
        if let Some(keeper) = stores.keeper.get() {
            return Ok(keeper.clone());
        }
        let shell = self.shell().clone();
        let found = stores.path.clone();
        let processes = !matches!(shell, Shell::Off);
        let environment = Environment {
            client: self.keystore_client()?,
            home: self.home().map(|(home, _)| home),
            aws: self.aws(),
            search_path: Arc::new(move |again| found.get(&shell, again)),
            processes,
        };
        let keeper = Arc::new(Keeper::new(environment));
        Ok(stores.keeper.get_or_init(|| keeper).clone())
    }

    /// Các thư mục để tìm chương trình trên máy.
    fn program_path(&self, again: bool) -> Vec<PathBuf> {
        self.keystores().path.get(self.shell(), again)
    }

    /// Giá trị lấy về được giữ lâu nhất chừng này.
    pub(crate) fn keystore_max_age(&self) -> Duration {
        let minutes = self.settings().vault.store_cache_min.min(60);
        Duration::from_secs(u64::from(minutes) * 60)
    }
}

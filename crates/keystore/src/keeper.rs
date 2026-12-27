//! Giữ giá trị đã lấy trong bộ nhớ và lấy lại khi quá tuổi.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock},
    time::{Duration, Instant},
};

use s1post_http::Client;
use serde_json::Value;
use tokio::sync::Mutex as AsyncMutex;

use crate::{
    Config, Place, Session, Sessions, Store, Trouble, TroubleKind, aws, command, hashicorp, now,
    onepassword, value::extract, wire::Wire,
};

/// Secret động sinh tài khoản mới mỗi lần đọc, nên tên và mật khẩu của một request phải lấy từ cùng một
/// tài liệu, kể cả khi người dùng đặt không giữ.
const PAIRED: Duration = Duration::from_secs(5);

/// Thư mục để tìm chương trình. `true` là tìm lại từ đầu, vì người dùng có thể vừa cài thêm.
pub type SearchPath = Arc<dyn Fn(bool) -> Vec<PathBuf> + Send + Sync>;

/// Những gì của máy mà việc lấy bí mật cần tới. Đưa từ ngoài vào để test không đọc của người dùng.
pub struct Environment {
    pub client: Client,
    pub home: Option<PathBuf>,
    /// Thư mục `~/.aws`.
    pub aws: Option<PathBuf>,
    pub search_path: SearchPath,
    /// `false` khi bản này không được chạy chương trình khác.
    pub processes: bool,
}

/// Một giá trị vừa lấy, và nó đã được giữ bao lâu.
#[derive(Clone, PartialEq, Eq)]
pub struct Found {
    pub value: String,
    pub age: Duration,
}

/// Một dòng khi duyệt kho. Không kèm giá trị.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// Chỗ lấy, hoặc chỗ để duyệt tiếp khi `folder`.
    pub place: String,
    pub folder: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub entries: Vec<Entry>,
    /// Đưa lại vào `after` để xem trang sau.
    pub next: Option<String>,
}

/// Kho trả lời được, và đăng nhập được chưa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reach {
    pub signed_in: bool,
    pub detail: String,
}

/// Biết được mà không gọi mạng.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// `until` là hạn của phiên, mili giây từ 1970.
    Ready {
        until: Option<i64>,
    },
    SignedOut,
    NoCredentials,
}

/// Một tài liệu lấy được từ kho.
pub(crate) struct Fetched {
    pub value: Value,
    /// Kho chỉ cho giữ chừng này.
    pub lease: Option<Duration>,
    /// Mỗi lần đọc sinh ra một bộ khác.
    pub dynamic: bool,
    /// Đổi liên tục, không được giữ.
    pub volatile: bool,
}

impl Fetched {
    pub fn plain(value: Value) -> Self {
        Self {
            value,
            lease: None,
            dynamic: false,
            volatile: false,
        }
    }
}

struct Held {
    value: Value,
    at: Instant,
    /// Đồng hồ máy còn chạy khi máy ngủ, `Instant` thì không.
    wall: i64,
    lease: Option<Duration>,
    dynamic: bool,
}

impl Held {
    fn age(&self) -> Duration {
        let wall = u64::try_from(now() - self.wall).unwrap_or_default();
        self.at.elapsed().max(Duration::from_millis(wall))
    }

    fn is_fresh(&self, max_age: Duration) -> bool {
        let mut limit = match self.dynamic {
            true => max_age.max(PAIRED),
            false => max_age,
        };
        if let Some(lease) = self.lease {
            limit = limit.min(lease.mul_f64(0.9));
        }
        self.age() < limit
    }
}

type Slot = Arc<AsyncMutex<Option<Held>>>;

/// Phần dùng chung của mọi lượt lấy: bộ đệm, phiên chỉ giữ trong bộ nhớ, khóa đăng nhập.
pub struct Keeper {
    client: RwLock<Client>,
    pub(crate) home: Option<PathBuf>,
    pub(crate) aws: Option<PathBuf>,
    pub(crate) search_path: SearchPath,
    processes: bool,
    /// Theo kết nối và tài liệu. Mỗi tài liệu một khóa, để nhiều nơi cùng cần thì chỉ gọi một lần.
    documents: Mutex<HashMap<(String, String), Slot>>,
    /// Phiên của những kết nối không nhớ đăng nhập.
    memory: Mutex<HashMap<String, Session>>,
    /// Khóa tạm suy ra được từ khóa đăng nhập, mất thì xin lại mà không phải hỏi ai.
    pub(crate) temporary: Mutex<HashMap<String, Session>>,
    logins: Mutex<HashMap<String, Arc<AsyncMutex<()>>>>,
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Keeper {
    pub fn new(environment: Environment) -> Self {
        Self {
            client: RwLock::new(environment.client),
            home: environment.home,
            aws: environment.aws,
            search_path: environment.search_path,
            processes: environment.processes,
            documents: Mutex::default(),
            memory: Mutex::default(),
            temporary: Mutex::default(),
            logins: Mutex::default(),
        }
    }

    /// Cài đặt mạng vừa đổi.
    pub fn set_client(&self, client: Client) {
        *self.client.write().unwrap_or_else(PoisonError::into_inner) = client;
    }

    pub(crate) fn wire<'a>(&self, store: &'a Store, sessions: &'a dyn Sessions) -> Wire<'a> {
        let client = self.client.read().unwrap_or_else(PoisonError::into_inner);
        Wire {
            client: client.clone(),
            sessions,
            store: &store.name,
            verify_tls: !matches!(&store.config, Config::HashiCorp(vault) if vault.skip_verify),
        }
    }

    pub(crate) fn allowed(&self, store: &Store) -> Result<(), Trouble> {
        if store.config.runs_programs() && !self.processes {
            return Err(Trouble::other(
                "bản này không được chạy chương trình trên máy nên không dùng được loại kho này",
            ));
        }
        Ok(())
    }

    fn slot(&self, store: &str, place: &Place) -> Slot {
        let key = (store.to_owned(), place.document_only().to_string());
        lock(&self.documents).entry(key).or_default().clone()
    }

    /// Giá trị ở `place`, lấy lại khi bản đang giữ đã cũ hơn `max_age`.
    pub async fn read(
        &self,
        store: &Store,
        place: &Place,
        max_age: Duration,
        sessions: &dyn Sessions,
    ) -> Result<Found, Trouble> {
        let (document, age) = self.document(store, place, max_age, sessions).await?;
        let value = extract(&document, place.field.as_deref())?;
        Ok(Found { value, age })
    }

    /// Tên các trường của tài liệu ở `place`, trống khi nó chỉ là một giá trị. Giá trị bị bỏ ngay ở đây.
    pub async fn fields(
        &self,
        store: &Store,
        place: &Place,
        max_age: Duration,
        sessions: &dyn Sessions,
    ) -> Result<Vec<String>, Trouble> {
        let (document, _) = self.document(store, place, max_age, sessions).await?;
        let fields = match document {
            Value::String(text) => serde_json::from_str(&text).unwrap_or_default(),
            other => other,
        };
        let names = fields
            .as_object()
            .map(|fields| fields.keys().cloned().collect());
        Ok(names.unwrap_or_default())
    }

    async fn document(
        &self,
        store: &Store,
        place: &Place,
        max_age: Duration,
        sessions: &dyn Sessions,
    ) -> Result<(Value, Duration), Trouble> {
        self.allowed(store)?;
        let slot = self.slot(&store.id, place);
        // Nơi đang lấy bị hủy thì khóa nhả ra và nơi chờ kế tiếp lấy tiếp.
        let mut held = slot.lock().await;
        if let Some(held) = held.as_ref().filter(|held| held.is_fresh(max_age)) {
            return Ok((held.value.clone(), held.age()));
        }
        *held = None;
        let fetched = self.fetch(store, place, sessions).await?;
        if !fetched.volatile {
            *held = Some(Held {
                value: fetched.value.clone(),
                at: Instant::now(),
                wall: now(),
                lease: fetched.lease,
                dynamic: fetched.dynamic,
            });
        }
        Ok((fetched.value, Duration::ZERO))
    }

    async fn fetch(
        &self,
        store: &Store,
        place: &Place,
        sessions: &dyn Sessions,
    ) -> Result<Fetched, Trouble> {
        match &store.config {
            Config::HashiCorp(config) => {
                let vault = hashicorp::Vault::new(self, store, config, sessions)?;
                vault.read(place).await
            }
            Config::Aws(config) => {
                aws::Aws::new(self, store, config, sessions)
                    .read(place)
                    .await
            }
            Config::OnePassword(config) => {
                onepassword::read(self, store, config, place, sessions).await
            }
            Config::Command(config) => command::read(self, store, config, place, sessions).await,
        }
    }

    fn held<T>(&self, store: &str, place: &Place, read: impl FnOnce(&Held) -> T) -> Option<T> {
        let key = (store.to_owned(), place.document_only().to_string());
        let slot = lock(&self.documents).get(&key)?.clone();
        // Đang lấy thì coi như chưa có.
        let held = slot.try_lock().ok()?;
        held.as_ref().map(read)
    }

    /// Giá trị đang giữ, không gọi mạng.
    pub fn peek(&self, store: &str, place: &Place, max_age: Duration) -> Option<String> {
        let field = place.field.as_deref();
        self.held(store, place, |held| {
            let fresh = held.is_fresh(max_age);
            fresh.then(|| extract(&held.value, field).ok()).flatten()
        })?
    }

    /// Giá trị của chỗ này đã được giữ bao lâu.
    pub fn age(&self, store: &str, place: &Place) -> Option<Duration> {
        self.held(store, place, Held::age)
    }

    /// Bỏ giá trị đang giữ của một kết nối, hoặc của mọi kết nối.
    pub fn forget(&self, store: Option<&str>) {
        match store {
            Some(store) => {
                lock(&self.documents).retain(|(own, _), _| own != store);
                lock(&self.temporary).remove(store);
            }
            None => {
                lock(&self.documents).clear();
                lock(&self.temporary).clear();
            }
        }
    }

    pub fn forget_place(&self, store: &str, place: &Place) {
        lock(&self.documents).remove(&(store.to_owned(), place.document_only().to_string()));
    }

    /// Két vừa khóa: không còn gì của kho ngoài được ở lại bộ nhớ.
    pub fn lock_up(&self) {
        self.forget(None);
        lock(&self.memory).clear();
    }

    pub(crate) fn session(&self, store: &Store, sessions: &dyn Sessions) -> Option<Session> {
        match store.remember {
            true => sessions.load(&store.id),
            false => lock(&self.memory).get(&store.id).cloned(),
        }
    }

    pub(crate) fn keep_session(
        &self,
        store: &Store,
        session: Option<Session>,
        sessions: &dyn Sessions,
    ) {
        if store.remember {
            sessions.save(&store.id, session.as_ref());
        } else {
            let mut memory = lock(&self.memory);
            match session {
                Some(session) => memory.insert(store.id.clone(), session),
                None => memory.remove(&store.id),
            };
        }
    }

    /// Giữ trong lúc đăng nhập, để nhiều nơi cùng cần thì chỉ đăng nhập một lần.
    pub(crate) fn login_lock(&self, store: &str) -> Arc<AsyncMutex<()>> {
        lock(&self.logins)
            .entry(store.to_owned())
            .or_default()
            .clone()
    }

    pub fn sign_out(&self, store: &Store, sessions: &dyn Sessions) {
        lock(&self.memory).remove(&store.id);
        sessions.save(&store.id, None);
        self.forget(Some(&store.id));
    }

    pub fn status(&self, store: &Store, sessions: &dyn Sessions) -> Status {
        match &store.config {
            Config::HashiCorp(config) => hashicorp::status(self, store, config, sessions),
            Config::Aws(config) => aws::Aws::new(self, store, config, sessions).status(),
            Config::OnePassword(config) => onepassword::status(store, config),
            Config::Command(_) => Status::Ready { until: None },
        }
    }

    pub async fn browse(
        &self,
        store: &Store,
        at: &str,
        after: Option<&str>,
        query: &str,
        sessions: &dyn Sessions,
    ) -> Result<Page, Trouble> {
        self.allowed(store)?;
        match &store.config {
            Config::HashiCorp(config) => {
                let vault = hashicorp::Vault::new(self, store, config, sessions)?;
                vault.browse(at, query).await
            }
            Config::Aws(config) => {
                let aws = aws::Aws::new(self, store, config, sessions);
                aws.browse(at, after, query).await
            }
            Config::OnePassword(config) => {
                onepassword::browse(self, store, config, at, query, sessions).await
            }
            Config::Command(_) => Err(Trouble::new(
                TroubleKind::Other,
                "kho chạy bằng lệnh không duyệt được. Gõ tên vào ô chỗ lấy",
            )),
        }
    }

    /// Liên lạc được không, và đăng nhập được chưa.
    pub async fn check(&self, store: &Store, sessions: &dyn Sessions) -> Result<Reach, Trouble> {
        self.allowed(store)?;
        match &store.config {
            Config::HashiCorp(config) => {
                hashicorp::Vault::new(self, store, config, sessions)?
                    .check()
                    .await
            }
            Config::Aws(config) => aws::Aws::new(self, store, config, sessions).check().await,
            Config::OnePassword(config) => onepassword::check(self, store, config, sessions).await,
            Config::Command(config) => command::check(self, config),
        }
    }

    /// Đường dẫn đầy đủ của chỗ, sau khi biết secret nằm ở mount nào. Kho khác giữ nguyên chữ.
    pub async fn resolve(
        &self,
        store: &Store,
        place: &Place,
        sessions: &dyn Sessions,
    ) -> Result<Place, Trouble> {
        match &store.config {
            Config::HashiCorp(config) => {
                let vault = hashicorp::Vault::new(self, store, config, sessions)?;
                vault.full(place).await
            }
            _ => Ok(place.clone()),
        }
    }
}

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use s1post_oauth::{AwsKeys, AwsPortal, Config, Grant, Token};
use tokio::{sync::Mutex as Gate, time::timeout};

use super::TokenError;

/// Hai cấu hình đăng nhập chờ nhau thì phải có lúc dừng.
const PATIENCE: Duration = Duration::from_secs(90);

/// Nơi cất token giữa các lần gửi. Token là bí mật, nên nơi cất phải mã hóa hoặc chỉ giữ trong bộ nhớ.
pub trait TokenStore: Send + Sync {
    fn load(&self, key: &str) -> Result<Option<Token>, String>;
    fn save(&self, info: &TokenInfo, token: &Token) -> Result<(), String>;
}

/// Token này là gì, để người dùng nhận ra nó trong danh sách.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenInfo {
    /// Dấu vân tay của cách lấy token. Cùng khóa là dùng chung token.
    pub key: String,
    pub name: String,
    pub origin: TokenOrigin,
    /// Đủ để làm mới token mà không cần request nào. Có client secret và mật khẩu ở dạng đọc được, trừ
    /// những giá trị lấy từ két: ở đó chỉ còn tên mục.
    pub config: Option<Box<Config>>,
    /// Như `config`, cho phiên đăng nhập AWS.
    pub portal: Option<AwsPortal>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenOrigin {
    OAuth {
        grant: Grant,
        host: String,
        scope: Option<String>,
    },
    /// ID của request đăng nhập.
    Request(String),
    /// Phiên đăng nhập AWS IAM Identity Center.
    AwsSso { host: String },
}

impl TokenInfo {
    pub fn of(config: &Config) -> Self {
        let url = config.token_url.as_ref().or(config.auth_url.as_ref());
        let host = url.and_then(|url| {
            let url = url::Url::parse(url).ok()?;
            Some(match url.port() {
                Some(port) => format!("{}:{port}", url.host_str()?),
                None => url.host_str()?.to_owned(),
            })
        });
        let host = host.unwrap_or_default();
        Self {
            key: config.fingerprint(),
            name: config.token_name.clone().unwrap_or_else(|| host.clone()),
            origin: TokenOrigin::OAuth {
                grant: config.grant,
                host,
                scope: config.scope.clone(),
            },
            config: Some(Box::new(config.clone())),
            portal: None,
        }
    }
}

/// Kho token cùng các khóa để một token chỉ được lấy một lần dù nhiều request cùng cần.
pub struct Tokens {
    store: Box<dyn TokenStore>,
    gates: Mutex<HashMap<String, Arc<Gate<Latest>>>>,
    /// The chain holding the left key is waiting for the right one.
    waits: Mutex<Vec<(String, String)>>,
    /// Khóa tạm của AWS chỉ sống vài giờ nên không cất đi đâu cả.
    roles: Mutex<HashMap<String, Role>>,
}

/// Khóa tạm đang có của một role, kèm phiên đã đổi ra nó.
type Role = Arc<Gate<Option<(String, AwsKeys)>>>;

/// Lần lấy gần nhất xong lúc nào, ra sao.
type Latest = Option<(Instant, Result<Token, TokenError>)>;

impl Tokens {
    pub fn new(store: impl TokenStore + 'static) -> Self {
        Self {
            store: Box::new(store),
            gates: Mutex::default(),
            waits: Mutex::default(),
            roles: Mutex::default(),
        }
    }

    pub fn load(&self, key: &str) -> Result<Option<Token>, TokenError> {
        self.store.load(key).map_err(TokenError::failed)
    }

    pub fn save(&self, info: &TokenInfo, token: &Token) -> Result<(), TokenError> {
        self.store.save(info, token).map_err(TokenError::failed)
    }

    /// Gets the token for a key, one caller at a time. Those waiting take the result of the one ahead,
    /// even a failure so that 20 requests do not try a wrong password 20 times, and even a token about to expire.
    ///
    /// `held` are the keys this calling chain already holds.
    pub(crate) async fn once<F>(
        &self,
        info: &TokenInfo,
        held: &[String],
        is_enough: impl Fn(&Token) -> bool,
        make: impl FnOnce(Option<Token>) -> F,
    ) -> Result<Token, TokenError>
    where
        F: Future<Output = Result<Token, TokenError>>,
    {
        let asked = Instant::now();
        let gate = self.gate(&info.key);
        let Some(queued) = self.queue(&info.key, held) else {
            // Waiting here would be two sides waiting for each other. Going on lets the chain meet the request
            // that waits for it and report it as it does with one thread.
            let token = make(self.load(&info.key)?).await?;
            self.save(info, &token)?;
            return Ok(token);
        };
        let latest = timeout(PATIENCE, gate.lock()).await;
        drop(queued);
        let mut latest =
            latest.map_err(|_| TokenError::failed("chờ lần lấy token khác quá lâu"))?;
        let saved = self.load(&info.key)?;
        if let Some(token) = saved.as_ref().filter(|token| is_enough(token)) {
            return Ok(token.clone());
        }
        if let Some((at, result)) = &*latest
            && *at > asked
        {
            return result.clone();
        }
        let result = match make(saved).await {
            Ok(token) => self.save(info, &token).map(|()| token),
            Err(error) => Err(error),
        };
        *latest = Some((Instant::now(), result.clone()));
        result
    }

    /// Records that the chain holding `held` is about to wait for `wanted`. `None` when the holder of
    /// `wanted`, followed through what it waits for, needs a key in `held`.
    fn queue(&self, wanted: &str, held: &[String]) -> Option<Queued<'_>> {
        let mut waits = self.waits.lock().unwrap_or_else(PoisonError::into_inner);
        let mut next = vec![wanted];
        let mut seen = HashSet::new();
        while let Some(key) = next.pop() {
            if held.iter().any(|one| one == key) {
                return None;
            }
            if seen.insert(key) {
                let further = waits.iter().filter(|(holder, _)| holder == key);
                next.extend(further.map(|(_, wanted)| wanted.as_str()));
            }
        }
        let added: Vec<_> = held
            .iter()
            .map(|one| (one.clone(), wanted.to_owned()))
            .collect();
        waits.extend(added.iter().cloned());
        Some(Queued {
            waits: &self.waits,
            added,
        })
    }

    pub(super) fn role(&self, key: &str) -> Role {
        let mut roles = self.roles.lock().unwrap_or_else(PoisonError::into_inner);
        roles.entry(key.to_owned()).or_default().clone()
    }

    fn gate(&self, key: &str) -> Arc<Gate<Latest>> {
        let mut gates = self.gates.lock().unwrap_or_else(PoisonError::into_inner);
        gates.entry(key.to_owned()).or_default().clone()
    }
}

/// One caller waiting for a key, removed when the wait ends or is abandoned.
struct Queued<'a> {
    waits: &'a Mutex<Vec<(String, String)>>,
    added: Vec<(String, String)>,
}

impl Drop for Queued<'_> {
    fn drop(&mut self) {
        let mut waits = self.waits.lock().unwrap_or_else(PoisonError::into_inner);
        for one in &self.added {
            if let Some(at) = waits.iter().position(|other| other == one) {
                waits.swap_remove(at);
            }
        }
    }
}

/// Chỉ nhớ tới khi chương trình tắt.
#[derive(Default)]
pub struct MemoryTokens(Mutex<HashMap<String, Token>>);

impl TokenStore for MemoryTokens {
    fn load(&self, key: &str) -> Result<Option<Token>, String> {
        let saved = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(saved.get(key).cloned())
    }

    fn save(&self, info: &TokenInfo, token: &Token) -> Result<(), String> {
        let mut saved = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        saved.insert(info.key.clone(), token.clone());
        Ok(())
    }
}

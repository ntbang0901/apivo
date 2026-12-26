use std::{
    collections::HashMap,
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
    /// Đủ để làm mới token mà không cần request nào. Có client secret và mật khẩu ở dạng đọc được.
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

/// Kho token cùng các khóa để một token chỉ được lấy một lần dù nhiều request cùng cần.
pub struct Tokens {
    store: Box<dyn TokenStore>,
    gates: Mutex<HashMap<String, Arc<Gate<LastFailure>>>>,
    /// Khóa tạm của AWS chỉ sống vài giờ nên không cất đi đâu cả.
    roles: Mutex<HashMap<String, Role>>,
}

/// Khóa tạm đang có của một role, kèm phiên đã đổi ra nó.
type Role = Arc<Gate<Option<(String, AwsKeys)>>>;

type LastFailure = Option<(Instant, TokenError)>;

impl Tokens {
    pub fn new(store: impl TokenStore + 'static) -> Self {
        Self {
            store: Box::new(store),
            gates: Mutex::default(),
            roles: Mutex::default(),
        }
    }

    pub fn load(&self, key: &str) -> Result<Option<Token>, TokenError> {
        self.store.load(key).map_err(TokenError::failed)
    }

    pub fn save(&self, info: &TokenInfo, token: &Token) -> Result<(), TokenError> {
        self.store.save(info, token).map_err(TokenError::failed)
    }

    /// Lấy token cho một khóa, mỗi lúc chỉ một nơi. Ai chờ xong mà thấy token vừa có dùng được thì dùng
    /// luôn; nơi đi trước vừa hỏng thì nhận chính lỗi đó, để 20 request không thử sai mật khẩu 20 lần.
    pub(crate) async fn once<F>(
        &self,
        info: &TokenInfo,
        is_enough: impl Fn(&Token) -> bool,
        make: impl FnOnce(Option<Token>) -> F,
    ) -> Result<Token, TokenError>
    where
        F: Future<Output = Result<Token, TokenError>>,
    {
        let asked = Instant::now();
        let gate = self.gate(&info.key);
        let mut last_failure = timeout(PATIENCE, gate.lock())
            .await
            .map_err(|_| TokenError::failed("chờ lần lấy token khác quá lâu"))?;
        let saved = self.load(&info.key)?;
        if let Some(token) = saved.as_ref().filter(|token| is_enough(token)) {
            return Ok(token.clone());
        }
        if let Some((at, error)) = &*last_failure
            && *at > asked
        {
            return Err(error.clone());
        }
        let result = match make(saved).await {
            Ok(token) => self.save(info, &token).map(|()| token),
            Err(error) => Err(error),
        };
        *last_failure = result
            .as_ref()
            .err()
            .map(|error| (Instant::now(), error.clone()));
        result
    }

    pub(super) fn role(&self, key: &str) -> Role {
        let mut roles = self.roles.lock().unwrap_or_else(PoisonError::into_inner);
        roles.entry(key.to_owned()).or_default().clone()
    }

    fn gate(&self, key: &str) -> Arc<Gate<LastFailure>> {
        let mut gates = self.gates.lock().unwrap_or_else(PoisonError::into_inner);
        gates.entry(key.to_owned()).or_default().clone()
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

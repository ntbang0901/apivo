//! Lấy giá trị bí mật từ kho ngoài. Giá trị chỉ sống trong bộ nhớ của [`Keeper`]; không gì ở đây ghi
//! xuống đĩa, trừ phiên đăng nhập mà nơi gọi tự cất qua [`Sessions`].

mod aws;
mod cache;
mod command;
mod config;
mod hashicorp;
mod keeper;
mod onepassword;
mod place;
mod process;
mod signin;
mod value;
mod wire;

use std::{collections::BTreeMap, fmt, time::Duration};

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use command::check_line;
pub use config::{
    AwsKeySource, AwsStore, CommandStore, Config, HashiCorp, Kind, OnePassword, OnePasswordSignIn,
    PasswordKind, VaultAuth,
};
pub use keeper::{Entry, Environment, Found, Keeper, Page, Reach, SearchPath, Status};
pub use place::Place;
pub use process::locate;
pub use signin::{Browser, Device, Step};

/// Một kết nối tới kho ngoài.
#[derive(Clone, Debug)]
pub struct Store {
    pub id: String,
    pub name: String,
    pub config: Config,
    pub credentials: Credentials,
    /// Phiên đăng nhập được cất qua [`Sessions`]. Tắt thì chỉ sống trong bộ nhớ.
    pub remember: bool,
}

/// Phần không bí mật của một kết nối, dạng app và dòng lệnh cùng cất.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub remember: bool,
    #[serde(flatten)]
    pub config: Config,
}

/// Token, mật khẩu, secret key… tên do từng kho đặt.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Credentials(pub BTreeMap<String, String>);

pub const TOKEN: &str = "token";
pub const SECRET_ID: &str = "secretId";
pub const PASSWORD: &str = "password";
pub const SECRET_ACCESS_KEY: &str = "secretAccessKey";
pub const SESSION_TOKEN: &str = "sessionToken";
pub const SERVICE_ACCOUNT_TOKEN: &str = "serviceAccountToken";

impl Credentials {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .get(name)
            .map(String::as_str)
            .filter(|value| !value.is_empty())
    }
}

/// Viết tay để giá trị không lọt vào log.
impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.0.keys()).finish()
    }
}

/// Phiên đăng nhập của một kết nối.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub token: String,
    pub refresh: Option<String>,
    /// Mili giây từ 1970.
    pub expires_at: Option<i64>,
    pub renewable: bool,
    /// Phần riêng của từng kho, ví dụ khóa tạm của AWS.
    #[serde(default)]
    pub more: Value,
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

/// Một lượt gọi thật tới kho. Cố ý không có chỗ cho body hay header, vì chúng chứa token và những
/// trường app không biết để che.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    /// Tên kết nối.
    pub store: String,
    /// Đường dẫn đã gọi hoặc lệnh đã chạy.
    pub what: String,
    /// Mã trạng thái, hoặc mã thoát của lệnh.
    pub status: Option<u16>,
    pub elapsed: Duration,
    pub error: Option<String>,
}

/// Nơi cất phiên đăng nhập và nghe các lượt gọi.
pub trait Sessions: Send + Sync {
    fn load(&self, store: &str) -> Option<Session>;
    fn save(&self, store: &str, session: Option<&Session>);
    fn called(&self, _: &Call) {}
    /// Bắt đầu hoặc thôi (`done`) đợi một giá trị phải lấy từ kho.
    fn reading(&self, _: &Store, _done: bool) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TroubleKind {
    /// Phải có người đăng nhập.
    SignIn,
    /// Phải có người gõ mã xác thực hai lớp.
    Code,
    /// Không có thứ cần lấy.
    Missing,
    Denied,
    Unreachable,
    /// Máy không có chương trình cần chạy.
    NoTool,
    /// Không tự biết secret nằm ở mount nào, người dùng phải nói rõ.
    Mount,
    Other,
}

/// Vì sao không lấy được. `message` là câu nói cho người dùng, không chứa bí mật.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub kind: TroubleKind,
    pub message: String,
}

impl Trouble {
    pub fn new(kind: TroubleKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn other(message: impl Into<String>) -> Self {
        Self::new(TroubleKind::Other, message)
    }

    pub(crate) fn missing(message: impl Into<String>) -> Self {
        Self::new(TroubleKind::Missing, message)
    }

    pub fn sign_in() -> Self {
        Self::new(TroubleKind::SignIn, "chưa đăng nhập")
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Trouble {}

pub(crate) fn now() -> i64 {
    let since = std::time::UNIX_EPOCH.elapsed();
    since.map_or(0, |since| {
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    })
}

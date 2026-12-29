//! Reads secret values from external stores. Values only live in the memory of [`Keeper`]; nothing
//! here writes to disk, except the sign-in session that the caller saves itself through
//! [`Sessions`].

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

/// A connection to an external store.
#[derive(Clone, Debug)]
pub struct Store {
    pub id: String,
    pub name: String,
    pub config: Config,
    pub credentials: Credentials,
    /// The sign-in session is saved through [`Sessions`]. Off means it only lives in memory.
    pub remember: bool,
}

/// The non-secret part of a connection, saved in this form by both the app and the command line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub remember: bool,
    #[serde(flatten)]
    pub config: Config,
}

/// Token, password, secret key… each store names its own.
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

/// Written by hand so values never reach a log.
impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.0.keys()).finish()
    }
}

/// The sign-in session of one connection.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub token: String,
    pub refresh: Option<String>,
    /// Milliseconds since 1970.
    pub expires_at: Option<i64>,
    pub renewable: bool,
    /// Store-specific part, for example the AWS temporary key.
    #[serde(default)]
    pub more: Value,
    /// [`Config::destination`] of the connection when it signed in. Set by the keeper.
    #[serde(default)]
    pub opened_on: String,
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

/// One real call to a store. There is deliberately no room for a body or headers, because they hold
/// tokens and fields the app does not know to mask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    /// Connection name.
    pub store: String,
    /// The path called or the command run.
    pub what: String,
    /// Status code, or the command's exit code.
    pub status: Option<u16>,
    pub elapsed: Duration,
    pub error: Option<String>,
}

/// Where sign-in sessions are saved and calls are heard.
pub trait Sessions: Send + Sync {
    fn load(&self, store: &str) -> Option<Session>;
    fn save(&self, store: &str, session: Option<&Session>);
    fn called(&self, _: &Call) {}
    /// Starts, or stops (`done`), waiting for a value that has to come from a store.
    fn reading(&self, _: &Store, _done: bool) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TroubleKind {
    /// Someone has to sign in.
    SignIn,
    /// Someone has to type a two-factor code.
    Code,
    /// There is nothing to fetch.
    Missing,
    Denied,
    Unreachable,
    /// The machine lacks the program to run.
    NoTool,
    /// The mount of the secret cannot be worked out; the user has to say.
    Mount,
    Other,
}

/// Why it could not be fetched. `message` is for the user and holds no secrets.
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
        Self::new(TroubleKind::SignIn, "not signed in")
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

use serde::{Deserialize, Serialize};

/// Time in seconds since 1970.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cookie {
    /// Empty when the server sends `Set-Cookie: abc` without `=`; then only `value` is sent back.
    pub name: String,
    pub value: String,
    /// Without a leading dot.
    pub domain: String,
    /// Sent only to the exact domain, not to subdomains.
    pub host_only: bool,
    pub path: String,
    /// `None` is a session cookie.
    pub expires: Option<i64>,
    /// `Max-Age` as it was set. The real expiry is in `expires`.
    pub max_age: Option<i64>,
    pub secure: bool,
    pub http_only: bool,
    /// `strict`, `lax` or `none`. Unknown values become `None`.
    pub same_site: Option<String>,
    pub created: i64,
}

/// Name, domain and path. When all three match it is one cookie: the later one overwrites the earlier.
pub(crate) type Slot = (String, String, String);

/// A cookie in the jar. The times here are in milliseconds: rounding would make short-lived cookies expire
/// up to a second early, and the written file would differ from the one read.
#[derive(Clone)]
pub(crate) struct Entry {
    cookie: Cookie,
    created_ms: i64,
    expires_ms: Option<i64>,
}

impl Entry {
    /// The second-based times in `cookie` are recomputed from the two millisecond times.
    pub(crate) fn new(cookie: Cookie, created_ms: i64, expires_ms: Option<i64>) -> Self {
        let mut entry = Self {
            cookie,
            created_ms,
            expires_ms,
        };
        entry.cookie.expires = expires_ms.map(|at| at.div_euclid(1000));
        entry.created_at(created_ms);
        entry
    }

    pub(crate) fn created_at(&mut self, ms: i64) {
        self.created_ms = ms;
        self.cookie.created = ms.div_euclid(1000);
    }

    pub(crate) fn cookie(&self) -> &Cookie {
        &self.cookie
    }

    pub(crate) fn created_ms(&self) -> i64 {
        self.created_ms
    }

    pub(crate) fn expires_ms(&self) -> Option<i64> {
        self.expires_ms
    }

    pub(crate) fn expired(&self, now_ms: i64) -> bool {
        self.expires_ms.is_some_and(|at| at <= now_ms)
    }

    pub(crate) fn slot(&self) -> Slot {
        let Cookie {
            name, domain, path, ..
        } = &self.cookie;
        (name.clone(), domain.clone(), path.clone())
    }
}

/// The message never contains the cookie value, because errors may end up in logs.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CookieError {
    #[error("could not read the cookie: {0}")]
    Syntax(String),
    #[error("the cookie was rejected: {0}")]
    Rejected(String),
    #[error("the cookie file has the wrong format: {0}")]
    File(String),
}

impl CookieError {
    /// Only the reason, to join into another sentence.
    pub(crate) fn into_reason(self) -> String {
        match self {
            Self::Syntax(reason) | Self::Rejected(reason) | Self::File(reason) => reason,
        }
    }
}

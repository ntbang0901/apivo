use std::borrow::Cow;
use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use s1post_core::{CookieStore, RefusedCookie, WireUrl};
use serde_json::Value;

use crate::accept::accept;
use crate::cookie::{Cookie, CookieError, Entry};
use crate::parse::SetCookie;
use crate::writer::Writer;
use crate::{date, domain, file, parse};

/// A cookie jar shared between threads.
///
/// The `*_at` functions take the current time (seconds since 1970) instead of reading the clock.
#[derive(Default)]
pub struct Jar {
    /// Ordered by creation. Overwriting keeps the old place, so `created` need not be compared when two
    /// cookies are created within the same second.
    pub(crate) entries: Mutex<Vec<Entry>>,
}

impl Jar {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the JSON that `tough-cookie` exports (`--export-cookie-jar` of command line runners).
    pub fn from_json(text: &str) -> Result<Self, CookieError> {
        Ok(Self {
            entries: Mutex::new(file::read(text, clock())?),
        })
    }

    pub fn to_json(&self) -> Value {
        let now = clock();
        let entries = self.lock();
        file::write(entries.iter().filter(|e| !e.expired(now)))
    }

    /// The cookies that will be sent to this URL, in the order of RFC 6265 section 5.4.
    pub fn matching(&self, url: &WireUrl) -> Vec<Cookie> {
        self.receivable(url, clock())
    }

    pub fn matching_at(&self, url: &WireUrl, now: i64) -> Vec<Cookie> {
        self.receivable(url, millis(now))
    }

    fn receivable(&self, url: &WireUrl, now: i64) -> Vec<Cookie> {
        let target = Target::new(url);
        let mut found: Vec<Cookie> = self
            .lock()
            .iter()
            .filter(|e| !e.expired(now) && target.receives(e.cookie()))
            .map(|e| e.cookie().clone())
            .collect();
        found.sort_by_key(|c| std::cmp::Reverse(c.path.len()));
        found
    }

    /// The value of the `Cookie` header for this URL.
    pub fn header_for_at(&self, url: &WireUrl, now: i64) -> Option<String> {
        header(self.matching_at(url, now))
    }

    /// Stores one cookie in the syntax of the `Set-Cookie` header.
    ///
    /// An expired cookie is a delete order: the old one is removed, and the returned one is not in the jar.
    pub fn set(&self, url: &WireUrl, set_cookie: &str) -> Result<Cookie, CookieError> {
        let now = clock();
        self.put_one(url, parse::parse(set_cookie, now)?, now)
    }

    pub fn set_at(&self, url: &WireUrl, set_cookie: &str, now: i64) -> Result<Cookie, CookieError> {
        let now = millis(now);
        self.put_one(url, parse::parse(set_cookie, now)?, now)
    }

    /// Stores a cookie already split into parts: `;` or `=` in the value do not become attributes.
    ///
    /// Empty `domain` and `path` are taken from the URL. `max_age` wins over `expires`; `created` is ignored.
    pub fn put(&self, url: &WireUrl, cookie: Cookie) -> Result<Cookie, CookieError> {
        let now = clock();
        let domain = cookie.domain.strip_prefix('.').unwrap_or(&cookie.domain);
        let parsed = SetCookie {
            domain: (!domain.is_empty()).then(|| domain.to_owned()),
            path: Some(cookie.path).filter(|path| path.starts_with('/')),
            expires_ms: match cookie.max_age {
                Some(age) => Some(date::after(now, age)),
                None => cookie.expires.map(millis),
            },
            max_age: cookie.max_age,
            secure: cookie.secure,
            http_only: cookie.http_only,
            same_site: cookie.same_site.as_deref().and_then(parse::same_site),
            host_only: cookie.host_only,
            name: cookie.name,
            value: cookie.value,
        };
        self.put_one(url, parsed.check()?, now)
    }

    fn put_one(&self, url: &WireUrl, parsed: SetCookie, now: i64) -> Result<Cookie, CookieError> {
        let entry = accept(url, parsed, now)?;
        let mut entries = self.lock();
        let mut writer = Writer::new(&mut entries, now);
        Ok(writer.put(entry))
    }

    /// Removes cookies with this name that this URL receives. Returns whether anything was removed.
    ///
    /// A `Secure` cookie or one with a deeper path is not removed by a URL that would not receive it.
    pub fn remove(&self, url: &WireUrl, name: &str) -> bool {
        let (target, now) = (Target::new(url), clock());
        let mut entries = self.lock();
        entries.retain(|e| !e.expired(now));
        let before = entries.len();
        entries.retain(|e| e.cookie().name != name || !target.receives(e.cookie()));
        entries.len() < before
    }

    /// Removes the cookies of one URL, or all of them when no URL is given.
    pub fn clear(&self, url: Option<&WireUrl>) {
        let mut entries = self.lock();
        match url.map(Target::new) {
            Some(target) => entries.retain(|e| !target.receives(e.cookie())),
            None => entries.clear(),
        }
    }

    /// Every unexpired cookie.
    pub fn all(&self) -> Vec<Cookie> {
        self.alive(clock())
    }

    pub fn all_at(&self, now: i64) -> Vec<Cookie> {
        self.alive(millis(now))
    }

    fn alive(&self, now: i64) -> Vec<Cookie> {
        self.lock()
            .iter()
            .filter(|e| !e.expired(now))
            .map(|e| e.cookie().clone())
            .collect()
    }

    /// No operation leaves the list half done, so another thread that panicked earlier did not corrupt
    /// the jar.
    pub(crate) fn lock(&self) -> MutexGuard<'_, Vec<Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl CookieStore for Jar {
    fn header_for(&self, url: &WireUrl) -> Option<String> {
        header(self.matching(url))
    }

    fn store(&self, url: &WireUrl, set_cookie: &[String]) -> Vec<RefusedCookie> {
        let now = clock();
        let mut entries = self.lock();
        let mut writer = Writer::new(&mut entries, now);
        let mut refused = Vec::new();
        // One broken cookie must not lose the rest.
        for text in set_cookie {
            match parse::parse(text, now).and_then(|parsed| accept(url, parsed, now)) {
                Ok(entry) => {
                    writer.put(entry);
                }
                Err(error) => refused.push(RefusedCookie {
                    name: parse::name_and_value(text).0.to_owned(),
                    reason: error.into_reason(),
                }),
            }
        }
        refused
    }
}

/// Cookie values are secrets, so only the count is printed.
impl fmt::Debug for Jar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Jar")
            .field("cookies", &self.lock().len())
            .finish()
    }
}

struct Target<'a> {
    host: String,
    path: Cow<'a, str>,
    secure: bool,
}

impl<'a> Target<'a> {
    fn new(url: &'a WireUrl) -> Self {
        let host = url.host.to_ascii_lowercase();
        Self {
            secure: domain::is_secure(url, &host),
            path: match url.path.as_str() {
                "" => "/".into(),
                path => domain::encoded_path(path),
            },
            host,
        }
    }

    fn receives(&self, cookie: &Cookie) -> bool {
        let same_place = if cookie.host_only {
            self.host == cookie.domain
        } else {
            domain::domain_match(&self.host, &cookie.domain)
        };
        same_place
            && domain::path_match(&self.path, &domain::encoded_path(&cookie.path))
            && (self.secure || !cookie.secure)
    }
}

fn header(cookies: Vec<Cookie>) -> Option<String> {
    let pairs: Vec<String> = cookies
        .into_iter()
        .map(|c| match c.name.as_str() {
            "" => c.value,
            name => format!("{name}={}", c.value),
        })
        .collect();
    (!pairs.is_empty()).then(|| pairs.join("; "))
}

fn millis(seconds: i64) -> i64 {
    seconds.saturating_mul(1000)
}

/// Milliseconds since 1970.
pub(crate) fn clock() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |passed| passed.as_millis() as i64)
}

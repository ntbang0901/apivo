//! A file downloaded from a web address, together with the files it refers to.

use std::{collections::HashMap, io, sync::Mutex};

use url::Url;

use super::lock;
use crate::secrets::is_secret_param;

/// Each file is one network call. Even finely split real specifications stay well below this.
const MOST_PAGES: usize = 500;

type Fetch = Box<dyn Fn(&Url) -> Result<Vec<u8>, String> + Send + Sync>;

/// An address with its account and any token taken out, and whether there was one. Other
/// parameters stay, since they may choose the document.
pub fn saved_address(mut url: Url) -> (String, bool) {
    const SECRET: [&str; 8] = [
        "token",
        "key",
        "secret",
        "password",
        "auth",
        "signature",
        "sig",
        "credential",
    ];
    let is_secret = |name: &str| {
        let name = name.to_ascii_lowercase();
        SECRET.iter().any(|part| name.ends_with(part)) || name.starts_with("x-amz-")
    };
    let is_secret = |name: &str| is_secret(name) || is_secret_param("", name);
    let had_account = !url.username().is_empty() || url.password().is_some();
    // Only fails when the address has no host, which a web address always has.
    let _ = url.set_username("");
    let _ = url.set_password(None);
    url.set_fragment(None);
    let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    let kept: Vec<&(String, String)> = pairs.iter().filter(|(name, _)| !is_secret(name)).collect();
    let had_token = kept.len() < pairs.len();
    if had_token {
        url.set_query(None);
        if !kept.is_empty() {
            url.query_pairs_mut()
                .extend_pairs(kept.iter().map(|(name, value)| (name, value)));
        }
    }
    (url.into(), had_account || had_token)
}

pub struct Page {
    name: String,
    bytes: Vec<u8>,
    /// Still carries the user name and token if the user pasted them, so it never leaves here.
    url: Url,
    /// The address the user gave, before any redirect.
    given: Url,
    fetch: Fetch,
    /// Changing an option reads again from the start without downloading again.
    known: Mutex<HashMap<String, Result<Vec<u8>, String>>>,
}

impl Page {
    pub fn new(
        name: String,
        bytes: Vec<u8>,
        url: Url,
        fetch: impl Fn(&Url) -> Result<Vec<u8>, String> + Send + Sync + 'static,
    ) -> Self {
        Self {
            name,
            bytes,
            given: url.clone(),
            url,
            fetch: Box::new(fetch),
            known: Mutex::default(),
        }
    }

    /// Reached from `given`, which may lead to a newer version another time.
    pub fn given_as(self, given: Url) -> Self {
        Self { given, ..self }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn full_address(&self) -> &str {
        self.given.as_str()
    }

    /// Whether remembering the address leaves an account or token behind.
    pub fn drops_a_secret(&self) -> bool {
        saved_address(self.given.clone()).1
    }

    /// The address to remember for downloading again, without anything secret.
    pub fn saved_address(&self) -> String {
        saved_address(self.given.clone()).0
    }

    /// The address without anything secret, for joining with relative addresses.
    pub fn address(&self) -> String {
        let mut url = self.url.clone();
        // Only fails when the address has no host, which a web address always has.
        let _ = url.set_username("");
        let _ = url.set_password(None);
        url.set_query(None);
        url.set_fragment(None);
        url.into()
    }

    /// Downloads a referenced file. Only from the host the user gave: a stranger's file must not
    /// make the app call into the user's internal network.
    pub fn open(&self, reference: &str) -> io::Result<Vec<u8>> {
        let joined = self.url.join(reference);
        let mut url = joined.map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
        if url.origin() != self.url.origin() {
            let message = format!(
                "{reference} is on a different host, so the app does not \
                download it by itself"
            );
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, message));
        }
        let _ = url.set_username(self.url.username());
        let _ = url.set_password(self.url.password());
        url.set_fragment(None);
        let key = url.to_string();
        if let Some(known) = lock(&self.known).get(&key) {
            return known.clone().map_err(io::Error::other);
        }
        if lock(&self.known).len() >= MOST_PAGES {
            let message = format!("this file refers to more than {MOST_PAGES} other files");
            return Err(io::Error::other(message));
        }
        let found = (self.fetch)(&url);
        lock(&self.known).insert(key, found.clone());
        found.map_err(io::Error::other)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use super::*;

    fn page(link: &str, count: &Arc<AtomicUsize>) -> Page {
        let count = count.clone();
        let fetch = move |url: &Url| {
            count.fetch_add(1, Ordering::Relaxed);
            Ok(url.to_string().into_bytes())
        };
        Page::new("a.yaml".into(), vec![], Url::parse(link).unwrap(), fetch)
    }

    #[test]
    fn a_remembered_address_keeps_no_secret_whatever_it_is_called() {
        let saved = |link: &str| saved_address(Url::parse(link).unwrap());
        for name in [
            "token",
            "api_key",
            "X-Amz-Date",
            "pwd",
            "pass",
            "passwd",
            "jwt",
            "sid",
            "sessionId",
            "passphrase",
            "otp",
        ] {
            let link = format!("https://a.test/api.yaml?{name}=hidden-1&version=2");
            let expected = ("https://a.test/api.yaml?version=2".to_owned(), true);
            assert_eq!(saved(&link), expected, "{name}");
        }
        let plain = "https://a.test/api.yaml?version=2&tokenType=x";
        assert_eq!(saved(plain), (plain.to_owned(), false));
    }

    #[test]
    fn files_are_only_taken_from_the_same_server_and_once() {
        let count = Arc::new(AtomicUsize::new(0));
        let page = page("https://who:pw@a.test:8443/x/y.yaml?token=hidden", &count);
        let open = |reference: &str| {
            page.open(reference)
                .map(|bytes| String::from_utf8(bytes).unwrap())
        };
        assert_eq!(
            open("b/c.yaml").unwrap(),
            "https://who:pw@a.test:8443/x/b/c.yaml"
        );
        assert_eq!(
            open("/c.yaml#/a").unwrap(),
            "https://who:pw@a.test:8443/c.yaml"
        );
        assert_eq!(
            open("https://a.test:8443/c.yaml").unwrap(),
            "https://who:pw@a.test:8443/c.yaml"
        );
        assert_eq!(count.load(Ordering::Relaxed), 2);
        for other in [
            "http://a.test:8443/c.yaml",
            "https://a.test/c.yaml",
            "//10.0.0.1/x",
            "file:///etc/passwd",
        ] {
            assert!(open(other).is_err(), "{other}");
        }
        assert_eq!(page.address(), "https://a.test:8443/x/y.yaml");
    }
}

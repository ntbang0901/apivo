//! A file downloaded from a web address, together with the files it refers to.

use std::{collections::HashMap, io, sync::Mutex};

use url::Url;

use super::lock;

/// Each file is one network call. Even finely split real specifications stay well below this.
const MOST_PAGES: usize = 500;

type Fetch = Box<dyn Fn(&Url) -> Result<Vec<u8>, String> + Send + Sync>;

pub struct Page {
    name: String,
    bytes: Vec<u8>,
    /// Still carries the user name and token if the user pasted them, so it never leaves here.
    url: Url,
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
            url,
            fetch: Box::new(fetch),
            known: Mutex::default(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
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

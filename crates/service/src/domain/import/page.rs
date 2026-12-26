//! Một file tải từ địa chỉ web, cùng những file mà nó nhắc tới.

use std::{collections::HashMap, io, sync::Mutex};

use url::Url;

use crate::space::lock;

/// Mỗi file là một lần gọi mạng. Đặc tả thật chia nhỏ tới đâu cũng chưa tới mức này.
const MOST_PAGES: usize = 500;

type Fetch = Box<dyn Fn(&Url) -> Result<Vec<u8>, String> + Send + Sync>;

pub(super) struct Page {
    name: String,
    bytes: Vec<u8>,
    /// Còn nguyên tên đăng nhập và token nếu người dùng đã dán, nên không đưa ra ngoài.
    url: Url,
    fetch: Fetch,
    /// Đổi lựa chọn là đọc lại từ đầu, không tải lại lần nữa.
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

    /// Địa chỉ không kèm thứ gì bí mật, để ghép với những địa chỉ tương đối.
    pub fn address(&self) -> String {
        let mut url = self.url.clone();
        // Chỉ hỏng khi địa chỉ không có máy chủ, mà địa chỉ web thì luôn có.
        let _ = url.set_username("");
        let _ = url.set_password(None);
        url.set_query(None);
        url.set_fragment(None);
        url.into()
    }

    /// Tải một file được nhắc tới. Chỉ tải từ chính máy chủ người dùng đã đưa: file của người lạ không
    /// được sai app gọi vào mạng nội bộ của người dùng.
    pub fn open(&self, reference: &str) -> io::Result<Vec<u8>> {
        let joined = self.url.join(reference);
        let mut url = joined.map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
        if url.origin() != self.url.origin() {
            let message = format!("{reference} nằm ở máy chủ khác nên app không tự tải");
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
            let message = format!("file này nhắc tới hơn {MOST_PAGES} file khác");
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
        let page = page("https://ai:mat@a.vn:8443/x/y.yaml?token=kin", &count);
        let open = |reference: &str| {
            page.open(reference)
                .map(|bytes| String::from_utf8(bytes).unwrap())
        };
        assert_eq!(
            open("b/c.yaml").unwrap(),
            "https://ai:mat@a.vn:8443/x/b/c.yaml"
        );
        assert_eq!(
            open("/c.yaml#/a").unwrap(),
            "https://ai:mat@a.vn:8443/c.yaml"
        );
        assert_eq!(
            open("https://a.vn:8443/c.yaml").unwrap(),
            "https://ai:mat@a.vn:8443/c.yaml"
        );
        assert_eq!(count.load(Ordering::Relaxed), 2);
        for other in [
            "http://a.vn:8443/c.yaml",
            "https://a.vn/c.yaml",
            "//10.0.0.1/x",
            "file:///etc/passwd",
        ] {
            assert!(open(other).is_err(), "{other}");
        }
        assert_eq!(page.address(), "https://a.vn:8443/x/y.yaml");
    }
}

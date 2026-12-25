use std::{fmt, net::IpAddr, path::PathBuf, sync::Arc};

use s1post_core::CookieStore;

/// Cấu hình chung cho mọi request của một client.
#[derive(Clone, Default)]
pub struct ClientConfig {
    /// File PEM chứa CA tin thêm, ngoài CA của hệ điều hành.
    pub extra_ca: Vec<PathBuf>,
    /// Chọn chứng chỉ client theo URL; mục khớp đầu tiên được dùng.
    pub client_certs: Vec<ClientCert>,
    /// Ghi khóa phiên TLS để Wireshark giải mã được traffic.
    pub key_log: Option<PathBuf>,
    pub proxy: ProxyConfig,
    /// Ép tên miền về một địa chỉ, như `curl --resolve`.
    pub resolve: Vec<ResolveOverride>,
    pub cookies: Option<Arc<dyn CookieStore>>,
}

#[derive(Clone)]
pub struct ClientCert {
    /// Mẫu URL, ví dụ `https://*.example.com:443/*`. Rỗng nghĩa là mọi URL.
    ///
    /// Mẫu có scheme mà không ghi cổng thì chỉ khớp cổng mặc định của scheme, giống Postman.
    /// Muốn mọi cổng thì ghi `:*`.
    pub matches: Vec<String>,
    pub source: CertSource,
    pub passphrase: Option<String>,
}

impl fmt::Debug for ClientCert {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientCert")
            .field("matches", &self.matches)
            .field("source", &self.source)
            .field("passphrase", &hidden(&self.passphrase))
            .finish()
    }
}

#[derive(Clone, Debug)]
pub enum CertSource {
    /// `key` là `None` khi khóa nằm chung file với chứng chỉ.
    Pem {
        cert: PathBuf,
        key: Option<PathBuf>,
    },
    Pfx(PathBuf),
}

#[derive(Clone, Debug, Default)]
pub struct ProxyConfig {
    /// Quy tắc khớp đầu tiên được dùng, xét trước biến môi trường và hệ điều hành.
    pub rules: Vec<ProxyRule>,
    /// Đọc `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` theo thứ tự đó, và `NO_PROXY`.
    pub from_environment: bool,
    /// Đọc proxy đặt trong System Settings của macOS.
    pub from_system: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProxyKind {
    Http,
    Socks4,
    /// Proxy tự phân giải tên miền.
    Socks4a,
    Socks5,
    /// Proxy tự phân giải tên miền.
    Socks5h,
}

#[derive(Clone)]
pub struct ProxyRule {
    /// Mẫu URL. Rỗng nghĩa là mọi URL.
    pub matches: Vec<String>,
    /// Mẫu URL hoặc tên miền không đi qua proxy.
    pub bypass: Vec<String>,
    pub kind: ProxyKind,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    /// Luôn mở đường hầm `CONNECT`, kể cả với URL `http://`.
    pub tunnel: bool,
}

impl fmt::Debug for ProxyRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProxyRule")
            .field("matches", &self.matches)
            .field("bypass", &self.bypass)
            .field("kind", &self.kind)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &hidden(&self.password))
            .field("tunnel", &self.tunnel)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolveOverride {
    pub host: String,
    /// `None` nghĩa là mọi cổng.
    pub port: Option<u16>,
    pub address: IpAddr,
}

fn hidden(secret: &Option<String>) -> Option<&'static str> {
    secret.as_ref().map(|_| "***")
}

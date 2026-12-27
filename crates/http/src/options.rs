use std::{sync::Arc, time::Duration};

use bytes::Bytes;
use s1post_core::{Headers, Request};

use crate::{Halt, ProxyRule, Upgrade};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VersionChoice {
    /// HTTP/2 khi server đồng ý qua ALPN, không thì HTTP/1.1.
    #[default]
    Auto,
    Http1,
    /// Chỉ HTTP/2 với `https://`. Với `http://` thì vẫn là HTTP/1.1, giống Postman: người chọn
    /// HTTP/2 cho server thật hay đổi URL sang server đang viết trên máy.
    Http2,
    /// Chỉ HTTP/2. Với `http://` thì gửi thẳng HTTP/2 không hỏi trước.
    Http2Direct,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TlsVersion {
    Tls10,
    Tls11,
    Tls12,
    Tls13,
}

/// Kết nối nào được dùng cho lần gửi này.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConnectionUse {
    /// Dùng lại kết nối rảnh nếu có.
    #[default]
    Shared,
    /// Các lần gửi cùng số đi trên cùng một kết nối và không chia cho ai khác.
    /// NTLM cần điều này vì nó xác thực kết nối, không xác thực từng request.
    Pinned(u64),
}

#[derive(Clone)]
pub struct SendOptions {
    pub version: VersionChoice,
    /// Server được im lặng nhiều nhất bao lâu, giống Postman. Có thêm dữ liệu hay sang lượt
    /// redirect mới thì tính lại từ đầu. `None` là không giới hạn.
    pub timeout: Option<Duration>,
    pub follow_redirects: bool,
    pub max_redirects: u32,
    /// Giữ method và body với mọi mã 3xx. Tắt thì chỉ 307 và 308 giữ.
    pub keep_method_on_redirect: bool,
    /// Vẫn gửi `Authorization` khi redirect sang origin khác.
    pub keep_authorization_on_redirect: bool,
    pub send_referer_on_redirect: bool,
    pub verify_tls: bool,
    pub disabled_tls: Vec<TlsVersion>,
    /// Tên cipher của OpenSSL, gồm cả bộ của TLS 1.3. Rỗng là dùng mặc định.
    pub ciphers: Vec<String>,
    /// Chấp nhận response sai chuẩn HTTP/1.1.
    pub lenient: bool,
    /// Tính trên body đã giải nén. `None` là không giới hạn.
    pub max_body: Option<u64>,
    pub max_headers: Option<usize>,
    /// Gửi body bằng `Transfer-Encoding: chunked` thay cho `Content-Length`.
    pub chunked: bool,
    pub use_cookies: bool,
    /// Tên viết thường của những header không được tự thêm. Client xét `host` và
    /// `content-length`, những tên khác thuộc về bên dựng request.
    pub hidden_headers: Vec<String>,
    /// Tên các header theo thứ tự muốn gửi, dùng khi gửi lại cho giống lần trước. Header không
    /// có tên ở đây đứng cuối. Rỗng là theo thứ tự trong request.
    pub header_order: Vec<String>,
    pub connection: ConnectionUse,
    /// `None` là theo cấu hình của client.
    pub proxy: Option<ProxyOverride>,
    pub observer: Option<Arc<dyn Observer>>,
    /// Bấm thì lần gửi kết thúc bằng [`HttpError::Stopped`](crate::HttpError::Stopped).
    pub halt: Option<Arc<Halt>>,
    pub guard: Option<Arc<dyn Guard>>,
    /// Xin đổi giao thức trên chính kết nối này, như WebSocket.
    pub upgrade: Option<Upgrade>,
}

impl Default for SendOptions {
    fn default() -> Self {
        Self {
            version: VersionChoice::Auto,
            timeout: None,
            follow_redirects: true,
            max_redirects: 10,
            keep_method_on_redirect: false,
            keep_authorization_on_redirect: false,
            send_referer_on_redirect: true,
            verify_tls: true,
            disabled_tls: vec![],
            ciphers: vec![],
            lenient: false,
            max_body: None,
            max_headers: None,
            chunked: false,
            use_cookies: true,
            hidden_headers: vec![],
            header_order: vec![],
            connection: ConnectionUse::Shared,
            proxy: None,
            observer: None,
            halt: None,
            guard: None,
            upgrade: None,
        }
    }
}

impl SendOptions {
    /// Người dùng đã tắt việc tự thêm header này.
    pub fn hides(&self, name: &str) -> bool {
        let hidden = |other: &String| other.eq_ignore_ascii_case(name);
        self.hidden_headers.iter().any(hidden)
    }
}

/// Proxy của riêng một lần gửi, gồm cả các lượt redirect của nó.
#[derive(Clone, Debug)]
pub enum ProxyOverride {
    Direct,
    /// Nằm trong `Arc` để [`SendOptions`] không phình ra: nó đi theo mọi tầng gọi lồng nhau.
    Via(Arc<ProxyRule>),
}

/// Người gác cửa: được hỏi trước mỗi lượt đi ra mạng, kể cả lượt do redirect.
pub trait Guard: Send + Sync {
    /// Bỏ khỏi `request` những phần không được tới máy trong URL của nó, rồi trả về lời báo. Phần
    /// không bỏ được thì từ chối cả lượt. `redirected` là máy trước bảo đi tới đây, không phải người
    /// dùng.
    fn check(&self, request: &mut Request, redirected: bool) -> Result<Option<String>, Barred>;
}

/// Bí mật này không được phép tới máy đó.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Barred {
    pub secret: String,
    /// Tên máy, kèm cổng khi URL có ghi.
    pub host: String,
    pub redirected: bool,
}

/// Nhận tin trong lúc gửi, để hiện dần response dài hoặc luồng SSE.
pub trait Observer: Send + Sync {
    fn on_progress(&self, progress: Progress);
}

#[derive(Clone, Debug)]
pub enum Progress {
    /// Header của response đã về. Mỗi lần redirect báo một lần.
    Started { status: u16, headers: Headers },
    /// Một đoạn body đã giải nén.
    Chunk(Bytes),
}

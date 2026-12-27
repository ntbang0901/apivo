use std::{net::SocketAddr, sync::Arc, time::Duration};

use bytes::Bytes;
use s1post_core::{Headers, Request, WireUrl};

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
    /// SHA-256 của chứng chỉ server phải trình ra. Có thì thay cho mọi kiểm tra tên và hạn, và
    /// chứng chỉ khác thì không byte nào được gửi.
    pub pin: Option<[u8; 32]>,
    /// Tên dùng cho SNI và để kiểm chứng chỉ thay cho máy trong URL.
    pub server_name: Option<String>,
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
    /// Những địa chỉ gốc được trả lời ở nơi khác.
    pub detours: Vec<Detour>,
}

/// Request có URL dưới một địa chỉ gốc thì đi thẳng tới `to` bằng HTTP thường, không qua proxy. Mọi
/// thứ khác (chữ ký, cookie, quy tắc bí mật, báo cáo) vẫn theo URL trong request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detour {
    pub tls: bool,
    pub host: String,
    pub port: u16,
    /// Phần đầu của đường dẫn thuộc địa chỉ gốc, không có `/` ở cuối. Phần này được bỏ khi gửi đi.
    pub base: String,
    pub to: SocketAddr,
    /// Tên nơi trả lời, ghi vào thông tin kết nối.
    pub name: String,
}

impl Detour {
    /// Đường dẫn còn lại sau địa chỉ gốc, hoặc `None` khi URL không nằm dưới địa chỉ này.
    fn rest<'a>(&self, url: &'a WireUrl) -> Option<&'a str> {
        let host = |host: &str| host.trim_end_matches('.').to_ascii_lowercase();
        if url.is_tls() != self.tls
            || url.effective_port() != self.port
            || host(&url.host) != host(&self.host)
        {
            return None;
        }
        let rest = url.path.strip_prefix(&self.base)?;
        (rest.is_empty() || rest.starts_with('/')).then_some(rest)
    }
}

/// Nơi trả lời thay cho URL này. Địa chỉ gốc dài hơn được chọn trước.
pub(crate) fn detour_of<'a>(detours: &'a [Detour], url: &WireUrl) -> Option<(&'a Detour, String)> {
    let found = detours
        .iter()
        .filter_map(|detour| Some((detour, detour.rest(url)?)));
    let (detour, rest) = found.max_by_key(|(detour, _)| detour.base.len())?;
    let path = if rest.is_empty() { "/" } else { rest };
    let target = match &url.query {
        Some(query) => format!("{path}?{query}"),
        None => path.to_owned(),
    };
    Some((detour, target))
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
            pin: None,
            server_name: None,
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
            detours: vec![],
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
    /// Không còn kết nối rảnh nào nên phải mở kết nối mới tới nơi này, là server hoặc proxy.
    Connecting { to: String },
    /// Đã có kết nối và bắt đầu gửi.
    Sending,
    /// Header của response đã về. Mỗi lần redirect báo một lần.
    Started { status: u16, headers: Headers },
    /// Một đoạn body đã giải nén.
    Chunk(Bytes),
}

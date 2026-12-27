use std::{fmt, io, path::PathBuf, time::Duration};

use s1post_core::Hop;

use crate::Barred;

#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    #[error("không tìm thấy địa chỉ của {host}: {reason}")]
    Dns { host: String, reason: String },
    #[error("không kết nối được tới {address}: {}", explain(source))]
    Connect { address: String, source: io::Error },
    #[error("bắt tay TLS với {host} thất bại: {reason}")]
    Tls { host: String, reason: String },
    /// Vân tay chứng chỉ khác với vân tay đã ghim. `seen` trống khi server không trình chứng chỉ.
    #[error("the server at this address presented a certificate other than the pinned one")]
    WrongServer { seen: Option<[u8; 32]> },
    #[error("proxy {proxy} báo lỗi: {reason}")]
    Proxy { proxy: String, reason: String },
    /// `connecting` là hết giờ từ lúc còn đang nối, server chưa nhận được gì.
    #[error("{}", silence(*limit, *connecting))]
    Timeout { limit: Duration, connecting: bool },
    #[error("quá {max} lần chuyển hướng")]
    TooManyRedirects { max: u32 },
    #[error("server trả lời sai chuẩn HTTP: {0}")]
    Protocol(String),
    #[error("server đóng kết nối trước khi trả lời xong")]
    Closed,
    #[error("người dùng đã dừng nhận")]
    Stopped,
    #[error("response lớn hơn giới hạn {}", size(*limit))]
    BodyTooLarge { limit: u64 },
    #[error("header của response lớn hơn giới hạn {}", size(*limit as u64))]
    HeadersTooLarge { limit: usize },
    #[error("{}", barred(.0))]
    Barred(Barred),
    #[error("request không gửi được: {0}")]
    InvalidRequest(String),
    #[error("không đọc được {path}: {}", explain(source))]
    File { path: PathBuf, source: io::Error },
    #[error("lỗi mạng: {}", explain(.0))]
    Io(#[from] io::Error),
}

impl HttpError {
    /// Mã lỗi kiểu Node (`ECONNREFUSED`, `ENOTFOUND`, `ETIMEDOUT`…) vì script cũ so sánh với các mã này.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Dns { .. } => "ENOTFOUND",
            Self::Connect { source, .. } | Self::File { source, .. } | Self::Io(source) => {
                io_code(source)
            }
            Self::Tls { reason, .. } => tagged_code(reason).unwrap_or("EPROTO"),
            Self::WrongServer { .. } => "CERT_UNTRUSTED",
            Self::Proxy { reason, .. } => tagged_code(reason).unwrap_or("ECONNRESET"),
            Self::Timeout {
                connecting: true, ..
            } => "ETIMEDOUT",
            Self::Timeout { .. } => "ESOCKETTIMEDOUT",
            Self::TooManyRedirects { .. } => "ERR_TOO_MANY_REDIRECTS",
            Self::Protocol(reason) => tagged_code(reason).unwrap_or("HPE_INVALID_CONSTANT"),
            Self::Closed => "ECONNRESET",
            Self::Stopped => "ECONNABORTED",
            Self::BodyTooLarge { .. } => "ERR_BODY_TOO_LARGE",
            Self::HeadersTooLarge { .. } => "HPE_HEADER_OVERFLOW",
            Self::Barred(_) => "ERR_SECRET_BARRED",
            Self::InvalidRequest(reason) => tagged_code(reason).unwrap_or("ERR_INVALID_ARG_VALUE"),
        }
    }

    pub(crate) fn protocol(reason: &str, code: &str) -> Self {
        Self::Protocol(tagged(reason, code))
    }
}

fn barred(
    Barred {
        secret,
        host,
        redirected,
    }: &Barred,
) -> String {
    if *redirected {
        format!(
            "server chuyển hướng sang {host}, nơi \"{secret}\" trong két không được phép tới, nên dừng ở đây"
        )
    } else {
        format!("\"{secret}\" trong két không được phép gửi tới {host}, nên request chưa được gửi")
    }
}

fn silence(limit: Duration, connecting: bool) -> String {
    let limit = limit.as_millis();
    if connecting {
        format!("quá {limit} mili giây mà chưa kết nối được")
    } else {
        format!("server im lặng quá {limit} mili giây")
    }
}

/// Lỗi hệ điều hành hay gặp, viết cho người không quen với chúng.
pub(crate) fn explain(error: &io::Error) -> String {
    use io::ErrorKind as K;
    let text = match error.kind() {
        K::ConnectionRefused => "máy đó từ chối, có thể chưa có chương trình nào nghe ở cổng này",
        K::ConnectionReset | K::ConnectionAborted | K::BrokenPipe | K::UnexpectedEof => {
            "phía kia cắt ngang kết nối"
        }
        K::TimedOut => "không thấy trả lời",
        K::HostUnreachable => "không tới được máy này, có thể nó đang tắt hoặc ở mạng khác",
        K::NetworkUnreachable => "không ra được mạng, hãy kiểm tra kết nối mạng hoặc VPN",
        K::AddrNotAvailable => "máy hết cổng trống, hoặc địa chỉ này không dùng được",
        K::NotFound => "không có file này",
        K::PermissionDenied => "không có quyền",
        K::IsADirectory => "đây là thư mục, không phải file",
        _ => return error.to_string(),
    };
    text.to_owned()
}

/// Cùng cách tính với lúc gõ giới hạn: 1 KB là 1000 byte.
fn size(bytes: u64) -> String {
    match bytes {
        n if n >= 1_000_000 => format!("{} MB", tenths(n, 1_000_000)),
        n if n >= 1_000 => format!("{} KB", tenths(n, 1_000)),
        n => format!("{n} byte"),
    }
}

fn tenths(bytes: u64, unit: u64) -> f64 {
    (bytes as f64 / unit as f64 * 10.0).round() / 10.0
}

fn io_code(error: &io::Error) -> &'static str {
    use io::ErrorKind as K;
    match error.kind() {
        K::ConnectionRefused => "ECONNREFUSED",
        K::ConnectionReset | K::UnexpectedEof => "ECONNRESET",
        K::ConnectionAborted => "ECONNABORTED",
        K::TimedOut => "ETIMEDOUT",
        K::HostUnreachable => "EHOSTUNREACH",
        K::NetworkUnreachable => "ENETUNREACH",
        K::AddrNotAvailable => "EADDRNOTAVAIL",
        K::BrokenPipe => "EPIPE",
        K::NotFound => "ENOENT",
        K::PermissionDenied => "EACCES",
        K::IsADirectory => "EISDIR",
        _ => "EIO",
    }
}

/// Mã nằm trong ngoặc ở cuối câu báo lỗi: người dùng tra cứu được, và `code()` đọc lại được.
pub(crate) fn tagged(reason: &str, code: &str) -> String {
    debug_assert!(CODES.contains(&code), "{code} chưa có trong bảng");
    format!("{reason} ({code})")
}

fn tagged_code(reason: &str) -> Option<&'static str> {
    let (_, code) = reason.strip_suffix(')')?.rsplit_once('(')?;
    CODES.iter().copied().find(|known| *known == code)
}

const CODES: &[&str] = &[
    "CERT_HAS_EXPIRED",
    "CERT_NOT_YET_VALID",
    "CERT_REVOKED",
    "CERT_SIGNATURE_FAILURE",
    "CERT_UNTRUSTED",
    "DEPTH_ZERO_SELF_SIGNED_CERT",
    "ECONNRESET",
    "ENOTFOUND",
    "EPROTO",
    "ERR_HTTP2_ERROR",
    "ERR_HTTP2_SESSION_ERROR",
    "ERR_HTTP2_STREAM_ERROR",
    "ERR_INVALID_CHAR",
    "ERR_INVALID_HTTP_TOKEN",
    "ERR_INVALID_PROTOCOL",
    "ERR_INVALID_URL",
    "ERR_SOCKET_BAD_PORT",
    "ERR_TLS_CERT_ALTNAME_INVALID",
    "ERR_UNESCAPED_CHARACTERS",
    "HPE_CR_EXPECTED",
    "HPE_INVALID_CHUNK_SIZE",
    "HPE_INVALID_CONSTANT",
    "HPE_INVALID_CONTENT_LENGTH",
    "HPE_INVALID_HEADER_TOKEN",
    "HPE_INVALID_STATUS",
    "HPE_UNEXPECTED_CONTENT_LENGTH",
    "SELF_SIGNED_CERT_IN_CHAIN",
    "UNABLE_TO_GET_ISSUER_CERT",
    "UNABLE_TO_GET_ISSUER_CERT_LOCALLY",
    "UNABLE_TO_VERIFY_LEAF_SIGNATURE",
];

/// Gửi thất bại. `hops` giữ những lượt đã đi được, để console vẫn hiện cho người dùng xem.
///
/// Khi header của response đã về mà body bị đứt, lượt cuối vẫn có `response` với phần body
/// nhận được tới lúc đó.
#[derive(thiserror::Error)]
#[error("{error}")]
pub struct SendError {
    #[source]
    pub error: HttpError,
    pub hops: Vec<Hop>,
}

/// Header của các lượt có thể chứa mật khẩu, mà lỗi thì hay bị in nguyên ra log.
impl fmt::Debug for SendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendError")
            .field("error", &self.error)
            .field("hops", &self.hops.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_is_read_back_from_the_reason() {
        let expired = tagged("chứng chỉ đã hết hạn (hôm qua)", "CERT_HAS_EXPIRED");
        let tls = |reason: &str| HttpError::Tls {
            host: "h".into(),
            reason: reason.into(),
        };
        assert_eq!(tls(&expired).code(), "CERT_HAS_EXPIRED");
        assert_eq!(tls("server im lặng (lạ)").code(), "EPROTO");
        assert_eq!(
            HttpError::Protocol("x".into()).code(),
            "HPE_INVALID_CONSTANT"
        );
    }

    #[test]
    fn io_errors_use_node_names() {
        let refused = HttpError::Connect {
            address: "a".into(),
            source: io::ErrorKind::ConnectionRefused.into(),
        };
        assert_eq!(refused.code(), "ECONNREFUSED");
        assert_eq!(
            HttpError::Io(io::ErrorKind::TimedOut.into()).code(),
            "ETIMEDOUT"
        );
    }

    #[test]
    fn limits_and_system_errors_are_easy_to_read() {
        for (error, text) in [
            (
                HttpError::BodyTooLarge { limit: 8_388_608 },
                "giới hạn 8.4 MB",
            ),
            (
                HttpError::HeadersTooLarge { limit: 64_000 },
                "giới hạn 64 KB",
            ),
            (HttpError::BodyTooLarge { limit: 20 }, "giới hạn 20 byte"),
        ] {
            assert!(error.to_string().ends_with(text), "{error}");
        }
        // Số 61 là ECONNREFUSED trên macOS, 111 trên Linux.
        let number = if cfg!(target_os = "macos") { 61 } else { 111 };
        let refused = HttpError::Connect {
            address: "a".into(),
            source: io::Error::from_raw_os_error(number),
        };
        assert!(refused.to_string().contains("từ chối"), "{refused}");
    }
}

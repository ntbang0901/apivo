use std::{
    fmt,
    net::SocketAddr,
    time::{Duration, SystemTime},
};

use bytes::Bytes;
use serde::{Deserialize, Serialize};

use crate::{Body, Headers, RefusedCookie, WireUrl};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HttpVersion {
    Http10,
    Http11,
    Http2,
}

impl fmt::Display for HttpVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Http10 => "HTTP/1.0",
            Self::Http11 => "HTTP/1.1",
            Self::Http2 => "HTTP/2",
        })
    }
}

/// Request đã thay biến và mã hóa xong, sẵn sàng để ký rồi gửi.
#[derive(Clone, Debug)]
pub struct Request {
    pub method: String,
    pub url: WireUrl,
    pub headers: Headers,
    pub body: Body,
}

/// Request đúng như đã đi ra dây, gồm cả header do engine tự thêm.
#[derive(Clone, Debug)]
pub struct SentRequest {
    pub method: String,
    pub url: WireUrl,
    pub version: HttpVersion,
    pub headers: Headers,
    pub body: Body,
    pub header_bytes: u64,
    pub body_bytes: u64,
}

#[derive(Clone, Debug)]
pub struct Response {
    pub status: u16,
    /// Rỗng với HTTP/2, vì giao thức này không gửi phần chữ.
    pub reason: String,
    pub version: HttpVersion,
    pub headers: Headers,
    pub trailers: Headers,
    /// Đã giải nén.
    pub body: Bytes,
    pub header_bytes: u64,
    /// Số byte trên dây, tức là trước khi giải nén.
    pub body_bytes: u64,
    /// Có giá trị khi giải nén hỏng. Lúc đó `body` là byte thô nhận được.
    pub decode_error: Option<String>,
}

/// Thời gian từng pha. Pha không xảy ra (dùng lại kết nối, không có TLS) là `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timings {
    pub started_at: SystemTime,
    pub dns: Option<Duration>,
    pub tcp: Option<Duration>,
    pub tls: Option<Duration>,
    pub send: Duration,
    /// Từ lúc gửi xong tới byte đầu tiên của response.
    pub wait: Duration,
    pub download: Duration,
    pub total: Duration,
}

/// Một chứng chỉ trong chuỗi server gửi về. Thời điểm tính bằng giây từ 1970.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CertInfo {
    pub subject: String,
    pub issuer: String,
    pub serial: String,
    pub valid_from: i64,
    pub valid_to: i64,
    pub alt_names: Vec<String>,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TlsInfo {
    pub version: String,
    pub cipher: String,
    pub alpn: Option<String>,
    /// Lý do chứng chỉ không hợp lệ. Chỉ có khi người dùng đã tắt kiểm tra, vì nếu bật thì
    /// kết nối đã bị từ chối.
    pub verify_error: Option<String>,
    /// Chứng chỉ của server đứng đầu.
    pub certificates: Vec<CertInfo>,
    /// Có khi server hỏi chứng chỉ client.
    pub client: Option<ClientAuth>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientAuth {
    /// Chứng chỉ đã gửi đi. `None` khi app không có cái nào khớp địa chỉ. Khóa riêng không bao giờ
    /// nằm ở đây. Để trong `Box` vì `Hop` nằm trên ngăn xếp của những request lồng nhau nhiều tầng.
    pub certificate: Option<Box<CertInfo>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connection {
    pub local: Option<SocketAddr>,
    pub remote: Option<SocketAddr>,
    pub reused: bool,
    /// Địa chỉ proxy, không kèm mật khẩu.
    pub proxy: Option<String>,
    pub tls: Option<TlsInfo>,
    /// Tên mock đã trả lời thay cho máy chủ trong URL.
    pub mock: Option<String>,
}

/// Một lượt gửi và nhận. Mỗi lần redirect thêm một lượt.
#[derive(Clone, Debug)]
pub struct Hop {
    pub request: SentRequest,
    /// `None` khi lỗi xảy ra trước khi nhận được response.
    pub response: Option<Response>,
    pub timings: Timings,
    pub connection: Option<Connection>,
    pub refused_cookies: Vec<RefusedCookie>,
    /// Điều người dùng nên biết dù lượt này không hỏng, viết thành câu và không chứa bí mật.
    pub warnings: Vec<String>,
}

/// Kết quả gửi thành công. Luôn có ít nhất một lượt, và lượt cuối luôn có response.
#[derive(Clone, Debug)]
pub struct Exchange {
    earlier: Vec<Hop>,
    last: Hop,
    response: Response,
}

impl Exchange {
    /// `None` khi không có lượt nào hoặc lượt cuối thiếu response.
    pub fn new(mut hops: Vec<Hop>) -> Option<Self> {
        let last = hops.pop()?;
        let response = last.response.clone()?;
        Some(Self {
            earlier: hops,
            last,
            response,
        })
    }

    pub fn response(&self) -> &Response {
        &self.response
    }

    pub fn last(&self) -> &Hop {
        &self.last
    }

    pub fn hops(&self) -> impl Iterator<Item = &Hop> {
        self.earlier.iter().chain(std::iter::once(&self.last))
    }

    /// Tổng thời gian của mọi lượt, kể cả redirect.
    pub fn total_time(&self) -> Duration {
        self.hops().map(|hop| hop.timings.total).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hop(path: &str, status: Option<u16>, millis: u64) -> Hop {
        let url = WireUrl {
            scheme: "http".into(),
            username: None,
            password: None,
            host: "h".into(),
            port: None,
            path: path.into(),
            query: None,
            fragment: None,
        };
        Hop {
            request: SentRequest {
                method: "GET".into(),
                url,
                version: HttpVersion::Http11,
                headers: Headers::new(),
                body: Body::empty(),
                header_bytes: 0,
                body_bytes: 0,
            },
            response: status.map(|status| Response {
                status,
                reason: String::new(),
                version: HttpVersion::Http11,
                headers: Headers::new(),
                trailers: Headers::new(),
                body: Bytes::new(),
                header_bytes: 0,
                body_bytes: 0,
                decode_error: None,
            }),
            timings: Timings {
                started_at: SystemTime::UNIX_EPOCH,
                dns: None,
                tcp: None,
                tls: None,
                send: Duration::ZERO,
                wait: Duration::ZERO,
                download: Duration::ZERO,
                total: Duration::from_millis(millis),
            },
            connection: None,
            refused_cookies: vec![],
            warnings: vec![],
        }
    }

    #[test]
    fn last_hop_is_the_answer_and_time_adds_up() {
        let exchange =
            Exchange::new(vec![hop("/a", Some(302), 5), hop("/b", Some(200), 7)]).unwrap();
        assert_eq!(exchange.response().status, 200);
        assert_eq!(exchange.last().request.url.path, "/b");
        assert_eq!(exchange.hops().count(), 2);
        assert_eq!(exchange.total_time(), Duration::from_millis(12));
    }

    #[test]
    fn needs_a_final_response() {
        assert!(Exchange::new(vec![]).is_none());
        assert!(Exchange::new(vec![hop("/a", None, 1)]).is_none());
    }
}

//! Phần chung của mọi stream gRPC: nối với hạn riêng, đọc header, câu cho lỗi nối.

use std::time::Duration;

use s1post_core::{Headers, Request};
use s1post_grpc::status::{self, Reported};
use s1post_http::{Client, Duplex, HttpError, SendOptions};

/// Từ tra tên tới bắt tay TLS.
pub const CONNECT: Duration = Duration::from_secs(30);

pub const NOT_TLS: &str = "server này không dùng TLS";
pub const NEEDS_TLS: &str = "server đóng kết nối ngay, có thể nó cần TLS";
pub const WEB_PAGE: &str = "địa chỉ này trả lời như một trang web, không phải gRPC";

#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    #[error("{NOT_TLS}")]
    NotTls,
    #[error("{WEB_PAGE}")]
    NotHttp2,
    #[error("{NEEDS_TLS}")]
    NeedsTls,
    #[error(transparent)]
    Http(#[from] HttpError),
}

pub async fn open(
    client: &Client,
    request: Request,
    options: &SendOptions,
) -> Result<Duplex, ConnectError> {
    let tls = request.url.is_tls();
    let opening = tokio::time::timeout(CONNECT, client.open(request, options));
    let Ok(opened) = opening.await else {
        return Err(ConnectError::Http(HttpError::Timeout {
            limit: CONNECT,
            connecting: true,
        }));
    };
    opened.map_err(|error| match &error {
        HttpError::Tls { reason, .. } if tls && is_plain_reply(reason) => ConnectError::NotTls,
        HttpError::Protocol(reason) if reason.contains("không nói HTTP/2") => {
            ConnectError::NotHttp2
        }
        // Server cần TLS có khi đóng ngay từ lúc còn chào HTTP/2, có khi đợi tới lúc nhận request.
        _ => match silent_server(&error, tls) {
            Some(NEEDS_TLS) => ConnectError::NeedsTls,
            _ => ConnectError::Http(error),
        },
    })
}

/// Câu của `s1post-http` cho một server trả lời lời chào TLS bằng chữ thường.
fn is_plain_reply(reason: &str) -> bool {
    reason.contains("không nói TLS")
}

/// Câu nói rõ hơn khi server chưa trả lời gì mà kết nối đã hỏng.
pub fn silent_server(error: &HttpError, tls: bool) -> Option<&'static str> {
    match error {
        // Câu của `s1post-http` cho thứ đọc về không phải khung HTTP/2.
        HttpError::Protocol(reason) if reason.contains("HTTP/1.1") => Some(WEB_PAGE),
        // Server cần TLS thường đóng ngay khi nghe chữ thường.
        HttpError::Closed | HttpError::Io(_) if !tls => Some(NEEDS_TLS),
        _ => None,
    }
}

pub fn pairs(headers: &Headers) -> impl Iterator<Item = (&str, &str)> {
    headers
        .iter()
        .map(|header| (header.name.as_str(), header.value.as_str()))
}

pub fn reported(headers: &Headers) -> Option<Reported> {
    status::read(pairs(headers))
}

/// Trả lời không phải của một server gRPC: câu nói rõ nó là gì.
pub fn not_grpc(status: u16, headers: &Headers) -> Option<String> {
    let kind = headers.get("content-type").unwrap_or_default();
    let kind = kind.to_ascii_lowercase();
    if status == 200 && kind.starts_with("application/grpc") {
        return None;
    }
    Some(if kind.starts_with("text/html") {
        WEB_PAGE.to_owned()
    } else {
        format!("server trả HTTP {status}, không phải một trả lời gRPC")
    })
}

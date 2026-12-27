use bytes::{Bytes, BytesMut};
use s1post_core::Headers;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{Proxy, bracketed, socks};
use crate::{HttpError, ProxyKind, ResolveOverride, h1::HeadReader, net::BoxIo};

/// Nhờ proxy nối tới `host:port`. Sau hàm này `io` dùng được như nối thẳng, trừ những byte trả về:
/// chúng đến từ đích, đã bị đọc kèm câu trả lời của proxy, và chỉ có khi đích là bên nói trước.
pub(crate) async fn open_tunnel(
    io: &mut BoxIo,
    proxy: &Proxy,
    host: &str,
    port: u16,
    overrides: &[ResolveOverride],
) -> Result<Bytes, HttpError> {
    let result = match proxy.kind {
        ProxyKind::Http => http_connect(io, proxy, host, port).await,
        _ => socks::connect(io, proxy, host, port, overrides)
            .await
            .map(|()| Bytes::new()),
    };
    result.map_err(|fail| match fail {
        Fail::Proxy(reason) => HttpError::Proxy {
            proxy: proxy.label(),
            reason,
        },
        Fail::Other(error) => error,
    })
}

pub(super) enum Fail {
    Proxy(String),
    Other(HttpError),
}

impl From<std::io::Error> for Fail {
    fn from(_: std::io::Error) -> Self {
        Self::Proxy("đóng kết nối giữa chừng".into())
    }
}

async fn http_connect(io: &mut BoxIo, proxy: &Proxy, host: &str, port: u16) -> Result<Bytes, Fail> {
    let target = bracketed(host, port);
    let mut request = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n");
    if let Some(value) = proxy.authorization() {
        request.push_str(&format!("Proxy-Authorization: {value}\r\n"));
    }
    request.push_str("\r\n");
    io.write_all(request.as_bytes()).await?;
    io.flush().await?;

    let mut reader = HeadReader::new(true, None);
    let mut buf = BytesMut::new();
    let head = loop {
        match reader.next(&mut buf) {
            Ok(Some(head)) if head.status / 100 == 1 => continue,
            Ok(Some(head)) => break head,
            Ok(None) => {}
            Err(error) => return Err(Fail::Proxy(error.to_string())),
        }
        if io.read_buf(&mut buf).await? == 0 {
            return Err(Fail::Proxy("đóng kết nối trước khi trả lời CONNECT".into()));
        }
    };
    match head.status {
        200..300 => Ok(buf.freeze()),
        407 => Err(Fail::Proxy(login_problem(&head.headers, proxy))),
        status => {
            let reason = format!("không mở đường tới {target}: {status} {}", head.reason);
            Err(Fail::Proxy(reason.trim_end().to_owned()))
        }
    }
}

/// Gõ lại mật khẩu mãi cũng vô ích, có khi còn bị khóa tài khoản, nếu proxy đòi kiểu đăng nhập
/// mà ta chưa biết.
fn login_problem(headers: &Headers, proxy: &Proxy) -> String {
    let schemes: Vec<&str> = headers
        .get_all("Proxy-Authenticate")
        .filter_map(|value| value.split([' ', ',']).next())
        .filter(|scheme| !scheme.is_empty())
        .collect();
    let has_basic = schemes.iter().any(|s| s.eq_ignore_ascii_case("Basic"));
    if !schemes.is_empty() && !has_basic {
        let schemes = schemes.join(", ").escape_debug().to_string();
        return format!("đòi đăng nhập kiểu {schemes}, hiện chỉ hỗ trợ kiểu Basic (407)");
    }
    match proxy.authorization() {
        None => "đòi tên và mật khẩu (407)".into(),
        Some(_) => "không chấp nhận tên và mật khẩu đã nhập (407)".into(),
    }
}

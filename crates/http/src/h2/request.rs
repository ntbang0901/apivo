//! Đổi request sang dạng HTTP/2.

use http::{HeaderMap, HeaderName, HeaderValue, Uri};
use s1post_core::{Headers, Request};

use crate::{
    HttpError,
    prepare::{Outgoing, has_token},
};

pub(crate) fn size(headers: &Headers) -> usize {
    headers.iter().map(|h| h.name.len() + h.value.len()).sum()
}

/// Dựng request HTTP/2 và danh sách header thật sự được gửi (chữ thường, đã bỏ phần của HTTP/1).
pub(crate) fn request(
    request: &Request,
    outgoing: &Outgoing,
) -> Result<(http::Request<()>, Headers), HttpError> {
    let invalid =
        |what: &str| HttpError::InvalidRequest(format!("{what} không gửi được qua HTTP/2"));
    // Dạng HTTP/2 của Host, bắt buộc phải có dù người dùng đã tắt header Host.
    let host = request.url.host_header();
    let authority = outgoing.headers.get("Host").unwrap_or(&host);
    let scheme = if request.url.is_tls() {
        "https"
    } else {
        "http"
    };
    let uri = Uri::builder()
        .scheme(scheme)
        .authority(authority)
        .path_and_query(request.url.target())
        .build()
        .map_err(|_| invalid("URL hoặc header Host"))?;

    let mut kept = Headers::new();
    let mut map = HeaderMap::new();
    for header in &outgoing.headers {
        let name = header.name.to_ascii_lowercase();
        if is_connection_header(&name, &header.value, &outgoing.headers) {
            continue;
        }
        let what = format!("header \"{}\"", header.name);
        let key = HeaderName::from_bytes(name.as_bytes()).map_err(|_| invalid(&what))?;
        let value = HeaderValue::from_bytes(header.value.as_bytes()).map_err(|_| invalid(&what))?;
        map.append(key, value);
        kept.push(name, &header.value);
    }
    let mut built = http::Request::new(());
    *built.method_mut() =
        http::Method::from_bytes(request.method.as_bytes()).map_err(|_| invalid("method này"))?;
    *built.uri_mut() = uri;
    *built.version_mut() = http::Version::HTTP_2;
    *built.headers_mut() = map;
    Ok((built, kept))
}

/// RFC 9113 mục 8.2.2 cấm các header này; server tuân thủ sẽ hủy stream nếu nhận được.
fn is_connection_header(name: &str, value: &str, all: &Headers) -> bool {
    match name {
        "host" | "connection" | "keep-alive" | "proxy-connection" | "transfer-encoding"
        | "upgrade" | "http2-settings" => true,
        "te" => !value.trim().eq_ignore_ascii_case("trailers"),
        _ => has_token(all, "Connection", name),
    }
}

//! Turns the request into its HTTP/2 form.

use http::{HeaderMap, HeaderName, HeaderValue, Uri};
use s1post_core::{Headers, Request};

use crate::{
    HttpError,
    prepare::{Outgoing, has_token},
};

pub(crate) fn size(headers: &Headers) -> usize {
    headers.iter().map(|h| h.name.len() + h.value.len()).sum()
}

/// Builds the HTTP/2 request and the list of headers really sent (lowercase, HTTP/1 parts removed).
pub(crate) fn request(
    request: &Request,
    outgoing: &Outgoing,
) -> Result<(http::Request<()>, Headers), HttpError> {
    let invalid =
        |what: &str| HttpError::InvalidRequest(format!("{what} cannot be sent over HTTP/2"));
    // The HTTP/2 form of Host, required even when the user turned the Host header off.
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
        .map_err(|_| invalid("this URL or Host header"))?;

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
        http::Method::from_bytes(request.method.as_bytes()).map_err(|_| invalid("this method"))?;
    *built.uri_mut() = uri;
    *built.version_mut() = http::Version::HTTP_2;
    *built.headers_mut() = map;
    Ok((built, kept))
}

/// RFC 9113 section 8.2.2 forbids these headers; a compliant server resets the stream when it gets them.
fn is_connection_header(name: &str, value: &str, all: &Headers) -> bool {
    match name {
        "host" | "connection" | "keep-alive" | "proxy-connection" | "transfer-encoding"
        | "upgrade" | "http2-settings" => true,
        "te" => !value.trim().eq_ignore_ascii_case("trailers"),
        _ => has_token(all, "Connection", name),
    }
}

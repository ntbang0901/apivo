use s1post_core::{Hop, Request};

use crate::{HttpError, SendOptions, location, prepare::is_form};

pub(crate) struct Next {
    pub request: Request,
    /// Thứ tự header, giữ theo lượt trước như Postman.
    pub order: Vec<String>,
    /// Những gì người dùng gõ mà không được gửi tiếp.
    pub warning: Option<String>,
}

/// Request cho lượt kế tiếp, hoặc `None` khi response này là kết quả cuối.
pub(crate) fn next(
    request: &Request,
    hop: &Hop,
    options: &SendOptions,
) -> Result<Option<Next>, HttpError> {
    let Some(response) = &hop.response else {
        return Ok(None);
    };
    let target = response.headers.get("Location").map(str::trim);
    let (300..400, Some(target)) = (response.status, target.filter(|t| !t.is_empty())) else {
        return Ok(None);
    };
    let url = location::resolve(&request.url, target).map_err(HttpError::Protocol)?;

    let mut next = request.clone();
    let keep = options.keep_method_on_redirect || matches!(response.status, 307 | 308);
    if !keep {
        if next.method != "HEAD" {
            next.method = "GET".into();
        }
        next.body = s1post_core::Body::empty();
        for name in [
            "Content-Type",
            "Content-Length",
            "Transfer-Encoding",
            "Expect",
        ] {
            next.headers.remove(name);
        }
    }
    // Postman tính lại Host ở mọi lần redirect, kể cả khi vẫn cùng server.
    let mut recomputed = vec!["Host"];
    let form = is_form(&next.headers)
        .then(|| next.headers.get("Content-Type").map(str::to_owned))
        .flatten();
    if form.is_some() {
        recomputed.extend(["Content-Type", "Content-Length"]);
    }
    for name in &recomputed {
        next.headers.remove(name);
    }
    let mut dropped = vec![];
    let same_origin = request.url.same_origin(&url);
    if !same_origin {
        if !options.keep_authorization_on_redirect && next.headers.remove("Authorization") {
            dropped.push("Authorization");
        }
        if next.headers.remove("Cookie") {
            dropped.push("Cookie");
        }
    }
    if options.send_referer_on_redirect {
        let mut from = request.url.clone();
        from.fragment = None;
        // Giữ cách viết hoa thường mà người dùng đã gõ.
        let existing = next
            .headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case("Referer"));
        let name = existing.map_or_else(|| "Referer".to_owned(), |h| h.name.clone());
        next.headers.set(name, from.to_string());
    }
    if !options.hides("Host") {
        next.headers.push("Host", url.host_header());
    }
    // Chỉ khi chính Location mang tên đăng nhập, không phải khi nó thừa hưởng từ URL trước.
    let brought = !same_origin || url.username != request.url.username;
    if let Some(user) = &url.username
        && brought
        && !next.headers.contains("Authorization")
    {
        next.headers
            .push("Authorization", basic(user, url.password.as_deref()));
    }
    if let Some(kind) = form {
        next.headers.push("Content-Type", kind);
    }
    let warning = (!dropped.is_empty()).then(|| {
        let names = dropped.join(" và ");
        format!(
            "chuyển hướng sang máy khác ({}) nên không gửi kèm {names}",
            url.origin()
        )
    });
    let order = hop.request.headers.iter().map(|header| &header.name);
    let order = order.filter(|name| !recomputed.iter().any(|it| it.eq_ignore_ascii_case(name)));
    let order = order.cloned().collect();
    next.url = url;
    Ok(Some(Next {
        request: next,
        order,
        warning,
    }))
}

/// Tên và mật khẩu trong URL đang ở dạng `%xx`.
fn basic(user: &str, password: Option<&str>) -> String {
    let mut pair = location::percent_decode(user);
    pair.push(b':');
    pair.extend(location::percent_decode(password.unwrap_or_default()));
    format!("Basic {}", openssl::base64::encode_block(&pair))
}

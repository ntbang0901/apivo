use std::time::Duration;

use s1post_core::{Headers, Hop, Request};

use crate::{HttpError, SendOptions, location, prepare::is_form, upgrade};

pub(crate) struct Next {
    pub request: Request,
    /// Thứ tự header, giữ theo lượt trước như Postman.
    pub order: Vec<String>,
    /// Những gì người dùng gõ mà không được gửi tiếp.
    pub warning: Option<String>,
}

/// Thời gian đợi phần còn lại của body khi sẽ đi tiếp. Đọc hết thì kết nối dùng lại được, nhưng có
/// server quên ghi độ dài hoặc hứa một body không bao giờ tới.
const PATIENCE: Duration = Duration::from_millis(200);

/// Dài hơn mức này thì mở kết nối mới còn nhanh hơn đọc nốt.
const MOST: u64 = 1 << 20;

/// Cách đọc body của response mà ta sẽ đi theo `Location`: đọc qua loa, hỏng cũng không sao.
pub(crate) struct Skim(Duration);

/// `None` khi body này là kết quả cuối, phải đọc cho đủ.
pub(crate) fn skim(status: u16, headers: &Headers, options: &SendOptions) -> Option<Skim> {
    let followed = options.follow_redirects && target(status, headers).is_some();
    // Không được để người gửi hết kiên nhẫn trước.
    let limit = options.timeout.map_or(PATIENCE, |limit| limit / 2);
    followed.then(|| Skim(limit.min(PATIENCE)))
}

/// Giới hạn body, tính cả trường hợp chỉ đọc qua loa.
pub(crate) fn body_limit(skim: Option<&Skim>, options: &SendOptions) -> Option<u64> {
    match skim {
        Some(_) => Some(options.max_body.unwrap_or(MOST).min(MOST)),
        None => options.max_body,
    }
}

impl Skim {
    /// Trả về đã đọc hết body chưa.
    pub async fn whole<E>(self, reading: impl Future<Output = Result<(), E>>) -> bool {
        matches!(tokio::time::timeout(self.0, reading).await, Ok(Ok(())))
    }
}

/// Nơi response này bảo đi tới.
fn target(status: u16, headers: &Headers) -> Option<&str> {
    let target = headers.get("Location").map(str::trim);
    target.filter(|target| (300..400).contains(&status) && !target.is_empty())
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
    let Some(target) = target(response.status, &response.headers) else {
        return Ok(None);
    };
    // Server WebSocket hay chuyển hướng bằng địa chỉ `ws://`, mà kết nối thì mở như `http://`.
    let target = match &options.upgrade {
        Some(_) => upgrade::http_location(target),
        None => target.into(),
    };
    let url = location::resolve(&request.url, &target)?;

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

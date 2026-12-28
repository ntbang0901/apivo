use std::time::Duration;

use s1post_core::{Headers, Hop, Request};

use crate::{HttpError, SendOptions, location, prepare::is_form, upgrade};

pub(crate) struct Next {
    pub request: Request,
    /// Header order, kept from the previous hop as Postman does.
    pub order: Vec<String>,
    /// What the user typed that is not sent on.
    pub warning: Option<String>,
}

/// How long to wait for the rest of a body when moving on anyway. Reading it all lets the connection be
/// reused, but some servers forget the length or promise a body that never comes.
const PATIENCE: Duration = Duration::from_millis(200);

/// Past this size, opening a new connection is faster than reading the rest.
const MOST: u64 = 1 << 20;

/// How to read the body of a response whose `Location` will be followed: skim it, failure is fine.
pub(crate) struct Skim(Duration);

/// `None` when this body is the final result and has to be read completely.
pub(crate) fn skim(status: u16, headers: &Headers, options: &SendOptions) -> Option<Skim> {
    let followed = options.follow_redirects && target(status, headers).is_some();
    // Must not run out of patience before the sender does.
    let limit = options.timeout.map_or(PATIENCE, |limit| limit / 2);
    followed.then(|| Skim(limit.min(PATIENCE)))
}

/// The body limit, including the case of only skimming.
pub(crate) fn body_limit(skim: Option<&Skim>, options: &SendOptions) -> Option<u64> {
    match skim {
        Some(_) => Some(options.max_body.unwrap_or(MOST).min(MOST)),
        None => options.max_body,
    }
}

impl Skim {
    /// Returns whether the body was read to the end.
    pub async fn whole<E>(self, reading: impl Future<Output = Result<(), E>>) -> bool {
        matches!(tokio::time::timeout(self.0, reading).await, Ok(Ok(())))
    }
}

/// Where this response says to go.
fn target(status: u16, headers: &Headers) -> Option<&str> {
    let target = headers.get("Location").map(str::trim);
    target.filter(|target| (300..400).contains(&status) && !target.is_empty())
}

/// The request for the next hop, or `None` when this response is the final result.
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
    // WebSocket servers may redirect to a `ws://` address, and that connection opens like `http://`.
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
    // Postman recomputes Host on every redirect, even on the same server.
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
        // Keep the letter case the user typed.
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
    // Only when Location itself carries a login, not when it was inherited from the previous URL.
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
        let names = dropped.join(" and ");
        format!(
            "redirected to another host ({}), so the request was sent without {names}",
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

/// The name and password in a URL are in `%xx` form.
fn basic(user: &str, password: Option<&str>) -> String {
    let mut pair = location::percent_decode(user);
    pair.push(b':');
    pair.extend(location::percent_decode(password.unwrap_or_default()));
    format!("Basic {}", openssl::base64::encode_block(&pair))
}

//! From the user's `Request` to the list of headers that goes on the wire.

use s1post_core::{Header, Headers, Request};

use crate::SendOptions;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Framing {
    None,
    Length,
    Chunked,
}

/// Headers ready to send, with the matching way to send the body.
#[derive(Clone, Debug)]
pub(crate) struct Outgoing {
    pub headers: Headers,
    pub framing: Framing,
    pub expect_continue: bool,
    /// Whether the connection can be reused after the response, as far as the request is concerned.
    pub keep_alive: bool,
}

pub(crate) fn outgoing(
    request: &Request,
    options: &SendOptions,
    order: &[String],
    cookie: Option<String>,
) -> Outgoing {
    let mut headers = Headers::new();
    let typed_host = is_filled(request.headers.get("Host"));
    if !request.headers.contains("Host") && !options.hides("Host") {
        headers.push("Host", request.url.host_header());
    }
    let mut cookie = cookies(&request.headers, cookie);
    for header in &request.headers {
        if header.name.eq_ignore_ascii_case("Host") && !typed_host {
            // An empty Host line, usually from an empty variable: every server rejects it.
            if !options.hides("Host") {
                headers.push(&header.name, request.url.host_header());
            }
        } else if header.name.eq_ignore_ascii_case("Cookie") {
            // RFC 6265 section 5.4: a request has only one Cookie header.
            if let Some(all) = cookie.take() {
                headers.push(&header.name, all);
            }
        } else {
            headers.push(&header.name, &header.value);
        }
    }
    let body_len = request.body.len();
    // Cookies from the jar go exactly here, for compatibility.
    if (is_form(&headers) || body_len == 0)
        && let Some(stored) = cookie.take()
    {
        headers.push("Cookie", stored);
    }
    let framing = frame(&mut headers, request, options);
    if let Some(stored) = cookie {
        headers.push("Cookie", stored);
    }
    // The user may write a wrong length, or none, to test a server. But the server would then misread
    // the next request if the connection were reused.
    let length = headers.get("Content-Length");
    let honest = match framing {
        Framing::Length => {
            length == Some(&*body_len.to_string()) && !headers.contains("Transfer-Encoding")
        }
        Framing::Chunked => length.is_none(),
        Framing::None => length.is_none_or(|length| length == "0"),
    };
    Outgoing {
        expect_continue: body_len > 0 && has_token(&headers, "Expect", "100-continue"),
        keep_alive: honest && !has_token(&headers, "Connection", "close"),
        headers: arrange(&headers, order),
        framing,
    }
}

/// Picks how to send the body and adds the header that says how long it is.
fn frame(headers: &mut Headers, request: &Request, options: &SendOptions) -> Framing {
    let len = request.body.len();
    if has_token(headers, "Transfer-Encoding", "chunked") {
        return Framing::Chunked;
    }
    if headers.contains("Content-Length") {
        return Framing::Length;
    }
    if len > 0 && options.chunked {
        headers.push("Transfer-Encoding", "chunked");
        return Framing::Chunked;
    }
    if (len > 0 || !is_bodyless(&request.method)) && !options.hides("Content-Length") {
        headers.push("Content-Length", len.to_string());
    }
    if len == 0 {
        Framing::None
    } else {
        Framing::Length
    }
}

pub(crate) fn is_form(headers: &Headers) -> bool {
    headers.get("Content-Type").is_some_and(|kind| {
        let kind = kind.trim_start().as_bytes();
        kind.len() >= 10 && kind[..10].eq_ignore_ascii_case(b"multipart/")
    })
}

fn is_filled(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.trim().is_empty())
}

/// Reorders to match the previous send. Headers it did not have go last.
fn arrange(headers: &Headers, order: &[String]) -> Headers {
    let mut taken = vec![false; order.len()];
    let mut placed: Vec<(usize, &Header)> = vec![];
    for header in headers {
        let same = |at: &usize| order[*at].eq_ignore_ascii_case(&header.name);
        let mut places = (0..order.len()).filter(same);
        let at = places.clone().find(|at| !taken[*at]).or(places.next_back());
        if let Some(at) = at {
            taken[at] = true;
        }
        placed.push((at.unwrap_or(order.len()), header));
    }
    placed.sort_by_key(|(at, _)| *at);
    placed
        .iter()
        .map(|(_, header)| (&*header.name, &*header.value))
        .collect()
}

/// Every cookie of the request in one header: the ones typed, then the ones from the jar.
///
/// A jar cookie with the same name as a typed one is dropped. Some clients send both, but typing a cookie
/// again is usually meant to replace it.
fn cookies(headers: &Headers, stored: Option<String>) -> Option<String> {
    let name = |cookie: &str| Some(cookie.split_once('=')?.0.trim().to_owned());
    let typed: Vec<&str> = headers.get_all("Cookie").collect();
    let names: Vec<String> = typed
        .iter()
        .flat_map(|value| value.split(';'))
        .filter_map(name)
        .collect();
    let stored = stored.unwrap_or_default();
    let kept = stored.split("; ").filter(|cookie| {
        !cookie.is_empty() && name(cookie).is_none_or(|name| !names.contains(&name))
    });
    let kept = kept.collect::<Vec<_>>().join("; ");
    // Only one hand-written line and nothing to append: keep it byte for byte.
    if kept.is_empty()
        && let [only] = typed[..]
    {
        return Some(only.to_owned());
    }
    let trimmed = typed.iter().map(|value| value.trim_end_matches([';', ' ']));
    let parts: Vec<&str> = trimmed
        .chain([&*kept])
        .filter(|part| !part.is_empty())
        .collect();
    (!typed.is_empty() || !parts.is_empty()).then(|| parts.join("; "))
}

/// Whether a list header (`a, b`) contains this word.
pub(crate) fn has_token(headers: &Headers, name: &str, token: &str) -> bool {
    headers
        .get_all(name)
        .flat_map(|value| value.split(','))
        .any(|item| item.trim().eq_ignore_ascii_case(token))
}

/// Doing it twice is the same as doing it once (RFC 9110 section 9.2.2).
pub(crate) fn is_idempotent(method: &str) -> bool {
    matches!(
        method,
        "GET" | "HEAD" | "OPTIONS" | "TRACE" | "PUT" | "DELETE"
    )
}

/// The methods for which the reference sends no `Content-Length: 0` when there is no body.
fn is_bodyless(method: &str) -> bool {
    matches!(
        method,
        "GET" | "HEAD" | "DELETE" | "OPTIONS" | "TRACE" | "CONNECT"
    )
}

#[cfg(test)]
mod tests {
    use s1post_core::{Body, WireUrl};

    use super::*;

    fn cookies_sent(typed: &[(&str, &str)], stored: &str) -> Vec<(String, String)> {
        let request = Request {
            method: "GET".into(),
            url: WireUrl {
                scheme: "http".into(),
                username: None,
                password: None,
                host: "a".into(),
                port: None,
                path: "/".into(),
                query: None,
                fragment: None,
            },
            headers: typed.iter().copied().collect(),
            body: Body::empty(),
        };
        let sent = outgoing(&request, &SendOptions::default(), &[], Some(stored.into())).headers;
        let pairs = sent.iter().filter(|h| h.name != "Host");
        pairs.map(|h| (h.name.clone(), h.value.clone())).collect()
    }

    #[test]
    fn stored_cookies_join_the_typed_header_in_place() {
        for (typed, sent) in [
            ("z=9; a=mine", "z=9; a=mine; b=2"),
            (" a = mine;b=", " a = mine;b="),
            ("q=1;", "q=1; a=1; b=2"),
            ("", "a=1; b=2"),
            ("a", "a; a=1; b=2"),
        ] {
            let headers = [("X-1", "1"), ("cookie", typed), ("X-2", "2")];
            let expected = [("X-1", "1"), ("cookie", sent), ("X-2", "2")]
                .map(|(name, value)| (name.to_owned(), value.to_owned()));
            assert_eq!(cookies_sent(&headers, "a=1; b=2"), expected, "{typed:?}");
        }
    }

    #[test]
    fn typed_cookie_headers_become_one() {
        for (typed, stored, expected) in [
            (&["a=x", "c=3"][..], "a=1; b=2", "a=x; c=3; b=2"),
            (&["a=x;", "", "c=3"], "", "a=x; c=3"),
            (&["", ""], "", ""),
            (&["a=x; "], "", "a=x; "),
        ] {
            let headers: Vec<_> = typed
                .iter()
                .enumerate()
                .map(|(at, value)| (if at == 0 { "cookie" } else { "Cookie" }, *value))
                .collect();
            let sent = cookies_sent(&headers, stored);
            assert_eq!(
                sent,
                [("cookie".to_owned(), expected.to_owned())],
                "{typed:?}"
            );
        }
        assert_eq!(cookies_sent(&[], ""), []);
    }

    #[test]
    fn a_second_sending_follows_the_order_of_the_first() {
        let names = |headers: &Headers| {
            let names: Vec<_> = headers.iter().map(|h| h.name.clone()).collect();
            names.join(" ")
        };
        let headers: Headers = ["Host", "X", "New", "A", "x", "B", "Other"]
            .map(|name| (name, ""))
            .into_iter()
            .collect();
        for (order, expected) in [
            ("", "Host X New A x B Other"),
            ("B A X", "B A X x Host New Other"),
            ("x a b X gone", "X A B x Host New Other"),
        ] {
            let order: Vec<_> = order.split_whitespace().map(str::to_owned).collect();
            assert_eq!(names(&arrange(&headers, &order)), expected, "{order:?}");
        }
    }
}

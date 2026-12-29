//! Sends one request to a store and records the call.

use std::time::{Duration, Instant};

use s1post_core::{APP_NAME, Body, Headers, Request, Response, WireUrl};
use s1post_http::{Client, SendOptions};
use s1post_model::{Encoding, UrlDef};
use s1post_runner::Redactor;

use crate::{Call, Sessions, Trouble, TroubleKind};

/// One network call to a store, not following the request's timing settings.
const PATIENCE: Duration = Duration::from_secs(20);
const MOST: u64 = 2 * 1024 * 1024;

/// What is needed to call a connection.
pub(crate) struct Wire<'a> {
    pub client: Client,
    pub sessions: &'a dyn Sessions,
    /// Connection name, for the console line.
    pub store: &'a str,
    pub verify_tls: bool,
}

/// The store's base address. Only `http` and `https`, without credentials or parameters.
pub(crate) fn base(address: &str) -> Result<WireUrl, Trouble> {
    let address = address.trim();
    let wrong = |why: &str| Trouble::other(format!("store address \"{address}\" {why}"));
    if address.is_empty() {
        return Err(Trouble::other("enter the store address"));
    }
    let typed = if address.contains("://") {
        address.to_owned()
    } else {
        format!("https://{address}")
    };
    let url = UrlDef::parse(&typed)
        .to_wire(Encoding::Standard)
        .map_err(|_| wrong("is not valid"))?;
    if !matches!(url.scheme.as_str(), "http" | "https") {
        return Err(wrong("must start with http:// or https://"));
    }
    if url.username.is_some() || url.query.is_some() {
        return Err(wrong("must not include credentials or parameters"));
    }
    Ok(url)
}

pub(crate) fn request(
    method: &str,
    url: WireUrl,
    headers: &[(&str, &str)],
    body: Option<(&str, String)>,
) -> Request {
    let mut all = Headers::new();
    all.push("User-Agent", APP_NAME);
    for (name, value) in headers {
        all.push(*name, *value);
    }
    let mut content = Body::empty();
    if let Some((kind, text)) = body {
        all.push("Content-Type", kind);
        content.push_bytes(text);
    }
    Request {
        method: method.to_owned(),
        url,
        headers: all,
        body: content,
    }
}

impl Wire<'_> {
    /// Sends one call. `what` is the text written to the console and must not hold secrets.
    /// `hidden` lists values to mask if the server repeats them in an error, in the console and in
    /// the returned answer, since callers build messages from it.
    pub async fn send(
        &self,
        what: &str,
        request: Request,
        hidden: &[&str],
    ) -> Result<Response, Trouble> {
        let options = SendOptions {
            follow_redirects: false,
            use_cookies: false,
            verify_tls: self.verify_tls,
            timeout: Some(PATIENCE),
            max_body: Some(MOST),
            ..SendOptions::default()
        };
        let origin = request.url.origin();
        let started = Instant::now();
        let sent = tokio::time::timeout(PATIENCE, self.client.send(request, &options)).await;
        let mut redactor = Redactor::new();
        for secret in hidden {
            redactor.hide_encoded(secret);
        }
        let outcome = match sent {
            Ok(Ok(exchange)) => Ok(masked(exchange.response().clone(), &redactor)),
            Ok(Err(error)) => Err(error.error.to_string()),
            Err(_) => Err(format!("no response within {} seconds", PATIENCE.as_secs())),
        };
        let (status, error) = match &outcome {
            Ok(response) => (Some(response.status), said(response)),
            Err(reason) => (None, Some(reason.clone())),
        };
        self.sessions.called(&Call {
            store: self.store.to_owned(),
            what: what.to_owned(),
            status,
            elapsed: started.elapsed(),
            error: error.map(|text| redactor.text(&text).into_owned()),
        });
        outcome.map_err(|reason| {
            let reason = redactor.text(&reason).into_owned();
            Trouble::new(
                TroubleKind::Unreachable,
                format!(
                    "could not reach {origin}: {reason}. Check the address, the network and \
                    the VPN"
                ),
            )
        })
    }
}

/// Only an error answer is changed: a successful one may hold the new token.
fn masked(mut answer: Response, redactor: &Redactor) -> Response {
    if answer.status < 300 {
        return answer;
    }
    // Read as JSON first, or a secret written with escapes would not be recognized.
    let text = match serde_json::from_slice(&answer.body) {
        Ok(value) => redactor.known_value(value).to_string(),
        Err(_) => {
            let text = String::from_utf8_lossy(&answer.body);
            redactor.known(&text).into_owned()
        }
    };
    answer.body = text.into();
    answer
}

/// What the server says when it reports an error, shortened. A successful answer records nothing.
pub(crate) fn said(response: &Response) -> Option<String> {
    if response.status < 300 {
        return None;
    }
    let body: serde_json::Value = serde_json::from_slice(&response.body).unwrap_or_default();
    let listed = body["errors"].as_array().map(|errors| {
        let texts: Vec<&str> = errors.iter().filter_map(|error| error.as_str()).collect();
        texts.join("; ")
    });
    let named = ["message", "Message", "error_description", "error"]
        .iter()
        .find_map(|name| body[*name].as_str().map(str::to_owned));
    let kind = body["__type"].as_str().map(|kind| {
        let kind = kind.rsplit('#').next().unwrap_or(kind);
        format!("{kind}: {}", named.clone().unwrap_or_default())
    });
    let text = kind.or(listed).or(named).filter(|text| !text.is_empty())?;
    Some(text.chars().take(300).collect())
}

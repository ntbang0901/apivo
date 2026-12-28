//! One exchange: get or open a connection, send, read, and resend when the old connection turns out dead.

use std::time::Duration;

use s1post_core::{Hop, HttpVersion, Request, SentRequest};

use crate::{
    ConnectionUse, Detour, HttpError, SendOptions, VersionChoice,
    body::{BodyReader, check_files},
    client::Inner,
    failure::{Advice, Failure},
    h1::{Job, head_bytes},
    h2,
    options::detour_of,
    pool::{Lease, Wire},
    prepare::{Outgoing, has_token, is_idempotent, outgoing},
    route::Route,
    trace::Trace,
    validate::validate,
};

/// The first try, one for a dead old connection, one for a server that requires HTTP/1.1.
const MAX_ATTEMPTS: usize = 3;

pub(crate) async fn run(
    inner: &Inner,
    request: &Request,
    options: &SendOptions,
    order: &[String],
    trace: &Trace,
) -> Result<Option<Hop>, HttpError> {
    validate(request)?;
    let cookies = inner.cookies.as_ref().filter(|_| options.use_cookies);
    let cookie = cookies.and_then(|store| store.header_for(&request.url));
    let outgoing = outgoing(request, options, order, cookie);
    let detour = detour_of(&options.detours, &request.url);
    trace.begin(SentRequest {
        method: request.method.clone(),
        url: request.url.clone(),
        version: HttpVersion::Http11,
        headers: outgoing.headers.clone(),
        body: request.body.clone(),
        header_bytes: 0,
        body_bytes: 0,
    });
    check_files(&request.body).await?;
    attempts(inner, request, outgoing, detour, options, trace).await?;
    Ok(trace.finish())
}

async fn attempts(
    inner: &Inner,
    request: &Request,
    outgoing: Outgoing,
    detour: Option<(&Detour, String)>,
    options: &SendOptions,
    trace: &Trace,
) -> Result<(), HttpError> {
    let mut pinned = match options.connection {
        ConnectionUse::Pinned(number) => Some(inner.pool.pin(number).await),
        ConnectionUse::Shared => None,
    };
    let mut http1_only = has_token(&outgoing.headers, "Connection", "upgrade");
    let mut fresh = false;
    let mut attempt = 1;
    loop {
        let route = match &detour {
            Some((detour, target)) => Route::direct(detour, target.clone()),
            None => {
                Route::plan(inner, &request.url, &outgoing.headers, options, http1_only).await?
            }
        };
        let lease = match &mut pinned {
            Some(pinned) => match pinned.take(&route.key).filter(|_| !fresh) {
                Some(lease) => lease,
                None => route.open(inner, trace).await?,
            },
            None => shared(inner, &route, fresh, trace).await?,
        };
        let reused = lease.info.reused;
        trace.with(|c| c.connection = Some(lease.info.clone()));

        let failure = match exchange(request, &outgoing, options, &route, lease, trace).await {
            Ok(None) => return Ok(()),
            Ok(Some(lease)) => {
                match &mut pinned {
                    Some(pinned) => pinned.put(&route.key, lease),
                    None => give_back(inner, &route, lease, trace),
                }
                return Ok(());
            }
            Err((failure, broken)) => {
                if let Some(h2) = broken {
                    inner.pool.forget(&route.key, &h2);
                }
                failure
            }
        };
        let silent = !trace.with(|c| c.heard);
        let again = match failure.advice {
            Advice::GiveUp => false,
            Advice::Stale => reused && silent,
            Advice::Unknown => reused && silent && is_idempotent(&request.method),
            Advice::NotProcessed => silent,
            Advice::UseHttp1 => silent && options.version == VersionChoice::Auto,
        };
        if !again || attempt == MAX_ATTEMPTS {
            return Err(failure.error);
        }
        http1_only |= failure.advice == Advice::UseHttp1;
        fresh = true;
        attempt += 1;
        trace.restart();
    }
}

pub(crate) async fn shared(
    inner: &Inner,
    route: &Route,
    fresh: bool,
    trace: &Trace,
) -> Result<Lease, HttpError> {
    let pool = &inner.pool;
    if let Some(lease) = pool.take(&route.key, fresh) {
        return Ok(lease);
    }
    if !route.may_share {
        return route.open(inner, trace).await;
    }
    let turn = pool.queue(&route.key).await;
    if turn.is_some()
        && let Some(lease) = pool.take(&route.key, fresh)
    {
        return Ok(lease);
    }
    let opened = route.open(inner, trace).await;
    match &opened {
        Ok(Lease {
            wire: Wire::H2(h2),
            info,
        }) => pool.share(&route.key, h2, info),
        _ => pool.go_parallel(&route.key),
    }
    opened
}

type Broken = Option<h2::H2>;

/// Returns the connection to the pool when it can still be used.
async fn exchange(
    request: &Request,
    outgoing: &Outgoing,
    options: &SendOptions,
    route: &Route,
    lease: Lease,
    trace: &Trace,
) -> Result<Option<Lease>, (Failure, Broken)> {
    let Lease { wire, mut info } = lease;
    let mock = route.detour.as_ref().map(|(name, _)| name.clone());
    if info.mock != mock {
        info.mock = mock;
        trace.with(|c| c.connection = Some(info.clone()));
    }
    let body = BodyReader::new(&request.body);
    let host = request.url.host.as_str();
    let mut outgoing = outgoing.clone();
    if route.keeps_proxy_login() {
        outgoing.headers.remove("Proxy-Authorization");
    }
    match wire {
        Wire::H1(conn) => {
            let mut target = match &route.detour {
                Some((_, target)) => target.clone(),
                None => request.url.target(),
            };
            if let Some(proxy) = route.forwarder() {
                target = format!("http://{}{target}", request.url.host_header());
                if let Some(value) = proxy.authorization()
                    && !outgoing.headers.contains("Proxy-Authorization")
                {
                    outgoing.headers.push("Proxy-Authorization", value);
                }
            }
            let bytes = head_bytes(&request.method, &target, &outgoing.headers).len();
            trace.with(|c| {
                c.request.version = HttpVersion::Http11;
                c.request.headers = shown(outgoing.headers.clone(), route);
                c.request.header_bytes = bytes as u64;
            });
            let job = Job {
                method: &request.method,
                target: &target,
                outgoing: &outgoing,
                body,
                options,
                host,
                careful: info.reused && !is_idempotent(&request.method),
            };
            match conn.exchange(job, trace).await {
                Ok(conn) => Ok(conn.map(|conn| Lease {
                    wire: Wire::H1(conn),
                    info,
                })),
                Err(failure) => Err((failure, None)),
            }
        }
        Wire::H2(h2) => {
            let (built, headers) =
                h2::request(request, &outgoing).map_err(|error| (Failure::give_up(error), None))?;
            trace.with(|c| {
                c.request.version = HttpVersion::Http2;
                c.request.header_bytes = h2::size(&headers) as u64;
                c.request.headers = headers;
            });
            let kept = h2.clone();
            let result = h2
                .exchange(built, body, &outgoing, options, host, trace)
                .await;
            match result {
                Ok(()) => Ok(Some(Lease {
                    wire: Wire::H2(kept),
                    info,
                })),
                Err(failure) => {
                    let broken = failure.advice != Advice::GiveUp;
                    Err((failure, broken.then_some(kept)))
                }
            }
        }
    }
}

/// The proxy password is added from the settings, the user never typed it into the request, so it
/// must not reach the console or reports.
fn shown(mut headers: s1post_core::Headers, route: &Route) -> s1post_core::Headers {
    let secret = route.forwarder().and_then(|proxy| proxy.authorization());
    if secret.is_some() && headers.get("Proxy-Authorization") == secret.as_deref() {
        headers.set("Proxy-Authorization", "Basic ***");
    }
    headers
}

fn give_back(inner: &Inner, route: &Route, lease: Lease, trace: &Trace) {
    // The HTTP/2 connection has been in the pool since it was opened.
    if let Wire::H1(conn) = lease.wire {
        let keep = trace.with(|c| server_patience(&c.response.as_ref()?.headers));
        inner.pool.put(&route.key, conn, lease.info, keep);
    }
}

/// How soon the server says it will close (`Keep-Alive: timeout=5`). One second is taken off to avoid racing it.
fn server_patience(headers: &s1post_core::Headers) -> Option<Duration> {
    let value = headers.get("Keep-Alive")?;
    let seconds = value.split(',').find_map(|part| {
        let (name, seconds) = part.split_once('=')?;
        let named = name.trim().eq_ignore_ascii_case("timeout");
        named.then(|| seconds.trim().parse::<u64>().ok())?
    })?;
    Some(Duration::from_secs(seconds.saturating_sub(1)))
}

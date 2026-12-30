//! The stretch of road every call takes: router, key, rate limit, log.

use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    panic::AssertUnwindSafe,
    sync::Arc,
    time::Instant,
};

use apivo_wire::ErrorCode;
use axum::{
    Router,
    extract::{Query, RawPathParams, Request, rejection::RawPathParamsRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{MethodFilter, on},
};
use futures_util::FutureExt;

use super::{
    Call, Door, Endpoint, Spot, Target,
    body::json,
    error::{ApiError, Trouble},
    limit::Bucket,
};
use crate::{account, app::App, config::TlsMode, log, random};

/// The address of the peer, attached to each call by the connection code.
#[derive(Clone, Copy, Debug)]
pub struct Peer(pub SocketAddr);

/// A router of exactly the routes in the list.
pub fn router(app: &Arc<App>, endpoints: Vec<Endpoint>) -> Router {
    let mut router = Router::new();
    for endpoint in endpoints {
        let endpoint = Arc::new(endpoint);
        let app = app.clone();
        let filter = MethodFilter::try_from(endpoint.method.clone())
            .unwrap_or_else(|_| panic!("unknown method on {}", endpoint.path));
        router = router.route(
            endpoint.path,
            on(
                filter,
                move |path: Result<RawPathParams, RawPathParamsRejection>, request: Request| {
                    // A path that is not text is left empty: the key is still asked for, then
                    // nothing is found.
                    let spot = spot(endpoint.door, path.ok().as_ref(), request.uri().query());
                    dispatch(app.clone(), Some(endpoint.clone()), spot, request)
                },
            ),
        );
    }
    let app = app.clone();
    let nowhere = move |request: Request| {
        let spot = spot_of(Target::Server);
        dispatch(app.clone(), None, spot, request)
    };
    router
        .fallback(nowhere.clone())
        .method_not_allowed_fallback(nowhere)
}

fn spot_of(target: Target) -> Spot {
    Spot {
        target,
        workspace: String::new(),
        item: String::new(),
        last: String::new(),
        team: None,
    }
}

fn spot(door: Door, path: Option<&RawPathParams>, query: Option<&str>) -> Spot {
    let mut spot = spot_of(match door {
        Door::Key(_, target) => target,
        Door::Open(_) | Door::Session => Target::Server,
    });
    let asked: HashMap<String, String> = query
        .and_then(|query| {
            let uri = format!("/?{query}").parse().ok()?;
            Query::try_from_uri(&uri).ok().map(|query| query.0)
        })
        .unwrap_or_default();
    spot.team = asked.get("team").cloned();
    spot.item = asked.get("item").cloned().unwrap_or_default();
    for (name, value) in path.into_iter().flatten() {
        match name {
            "ws" => spot.workspace = value.to_owned(),
            "id" => spot.item = value.to_owned(),
            _ => spot.last = value.to_owned(),
        }
    }
    spot
}

async fn dispatch(
    app: Arc<App>,
    endpoint: Option<Arc<Endpoint>>,
    spot: Spot,
    request: Request,
) -> Response {
    let started = Instant::now();
    let mut call = Call {
        request_id: random::hex_id::<6>().unwrap_or_default(),
        ip: client_ip(&app, &request),
        route: endpoint.as_ref().map_or("?", |endpoint| endpoint.path),
        spot,
        badge: None,
        hash: [0; 32],
        app: app.clone(),
    };
    let (request_id, route) = (call.request_id.clone(), call.route);
    let mut account = None;
    if let Some(token) = bearer(request.headers()) {
        call.hash = account::token_hash(token);
    }
    let done = AssertUnwindSafe(enter(endpoint, call, request, &mut account))
        .catch_unwind()
        .await
        .unwrap_or_else(|_| Err(Trouble::Internal("a call panicked".into())));
    let mut response = done.unwrap_or_else(|trouble| {
        if let Trouble::Internal(error) = &trouble {
            app.log.error(app.clock.now(), Some(&request_id), error);
        }
        refuse(trouble, &request_id)
    });
    if let Ok(value) = HeaderValue::from_str(&request_id) {
        response.headers_mut().insert("x-request-id", value);
    }
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    app.log.call(
        app.clock.now(),
        &log::Call {
            id: &request_id,
            account: account.as_deref(),
            route,
            status: response.status().as_u16(),
            millis: started.elapsed().as_millis(),
        },
    );
    response
}

fn refuse(trouble: Trouble, request_id: &str) -> Response {
    let error = match trouble {
        Trouble::Api(error) => error,
        Trouble::Internal(_) => ApiError::new(
            ErrorCode::Internal,
            "the server failed; look up the request ID in the server log",
        ),
    };
    let status =
        StatusCode::from_u16(error.code.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut response = (status, json(&error.body(request_id))).into_response();
    if let Some(seconds) = error.retry_after {
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, seconds.into());
    }
    response
}

/// Who the caller is and whether they have calls left, and only then the work of the route.
async fn enter(
    endpoint: Option<Arc<Endpoint>>,
    mut call: Call,
    request: Request,
    account: &mut Option<String>,
) -> Result<Response, Trouble> {
    let app = call.app.clone();
    // A foreign web page open in the browser of someone on the network must not be able to call
    // here.
    if request.uri().path().starts_with("/api") && foreign_origin(&app, request.headers()) {
        return Err(Trouble::forbidden(
            "other websites may not call this server",
        ));
    }
    let take = |bucket: Bucket| {
        app.rates
            .take(bucket, app.clock.now())
            .map_err(Trouble::too_many)
    };
    let Some(endpoint) = endpoint else {
        take(Bucket::Address(call.ip))?;
        return Err(Trouble::not_found());
    };
    if let Door::Open(_) = endpoint.door {
        take(Bucket::Address(call.ip))?;
        return (endpoint.run)(call, None, request).await;
    }
    let found = match bearer(request.headers()) {
        Some(_) => {
            let found = call
                .read(|db, _, who| Ok((who.clone(), account::badge(db, &who.credential)?)))
                .await;
            match found {
                Err(Trouble::Api(error)) if error.code == ErrorCode::Unauthorized => None,
                other => Some(other?),
            }
        }
        None => None,
    };
    // Wrong keys also count against the address, or guessing keys would cost nothing.
    let Some((who, badge)) = found else {
        take(Bucket::Address(call.ip))?;
        return Err(Trouble::unauthorized());
    };
    take(Bucket::Key(who.credential.clone()))?;
    *account = Some(who.account.clone());
    app.presence.heard(&who.account, app.clock.now());
    account::session::touch(&app, &who.credential, &badge, call.ip).await;
    call.badge = Some(badge);
    (endpoint.run)(call, Some(who), request).await
}

/// Keys are only accepted in a header: query strings and cookies end up in logs or get sent by
/// foreign pages.
fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then(|| token.trim())
        .filter(|token| !token.is_empty())
}

pub(crate) fn foreign_origin(app: &App, headers: &HeaderMap) -> bool {
    headers.get(header::ORIGIN).is_some_and(|origin| {
        origin.to_str().map_or(true, |origin| {
            Some(&crate::config::origin(origin)) != app.origin.get()
        })
    })
}

/// `X-Forwarded-For` is only trusted behind a declared proxy, taking the rightmost address that is
/// not a proxy: the caller can write everything to its left.
fn client_ip(app: &App, request: &Request) -> IpAddr {
    let peer = request
        .extensions()
        .get::<Peer>()
        .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |peer| {
            peer.0.ip().to_canonical()
        });
    let trusted = &app.config.trusted_proxies;
    if app.config.tls != TlsMode::Proxy || !trusted.contains(&peer) {
        return peer;
    }
    let forwarded: Vec<&str> = request
        .headers()
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .collect();
    for one in forwarded.iter().rev() {
        match one.trim().parse::<IpAddr>() {
            Ok(ip) if trusted.contains(&ip) => {}
            Ok(ip) => return ip,
            Err(_) => break,
        }
    }
    peer
}

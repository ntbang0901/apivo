//! HTTP door to `s1post-service`, so the UI can run in a browser: during development and in UI tests.
//!
//! Whoever can call this door can read everything in the app, so it listens on this machine only,
//! requires a token generated on every start, and refuses foreign host names even if they resolve to 127.0.0.1.

use std::{path::PathBuf, sync::Arc};

use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use futures_util::stream;
use s1post_service::{ApiError, App, Events};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};

/// Enough for a very large collection pasted in for import.
const MAX_BODY: usize = 512 * 1024 * 1024;

/// Same rules as the Tauri window, so browser tests hit exactly what the real app blocks.
/// CodeMirror injects `<style>` elements, so styles have to be open.
pub const POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
    img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' blob:; \
    connect-src 'self'; frame-src 'self' blob: data:; object-src 'none'; base-uri 'none'; \
    form-action 'none'";

pub struct Bridge {
    pub app: App,
    pub token: String,
    /// Folder of the built UI. Empty when Vite serves the UI.
    pub dist: Option<PathBuf>,
}

struct Shared {
    app: App,
    token: String,
}

/// An unguessable 256-bit token.
pub fn new_token() -> Result<String, getrandom::Error> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub fn router(bridge: Bridge) -> Router {
    let shared = Arc::new(Shared {
        app: bridge.app,
        token: bridge.token,
    });
    let api = Router::new()
        .route("/rpc", post(rpc))
        .route("/events", get(events))
        .route("/blob/{*name}", get(blob))
        .route_layer(middleware::from_fn_with_state(shared.clone(), need_token))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(shared);
    let router = match bridge.dist {
        Some(dir) => api.fallback_service(ServeDir::new(dir)),
        None => api,
    };
    router
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(POLICY),
        ))
        .layer(middleware::from_fn(only_this_machine))
}

/// A hostile page can point its domain at 127.0.0.1 to get around the browser's same-origin rule,
/// but the `Host` header still carries its domain.
async fn only_this_machine(request: Request, next: Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .unwrap_or_default();
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    if matches!(name, "127.0.0.1" | "localhost" | "[::1]") {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

#[derive(Deserialize)]
struct Token {
    token: Option<String>,
}

/// A visualizer page runs foreign JavaScript and can read its own address, so that address must not
/// carry the token. The page name is a random string, and `App::blob` only finds the page by it.
const OPEN: &str = "/blob/visualizer/";

/// `<img>` and `<iframe>` cannot send headers, so the token is also accepted in the query.
async fn need_token(
    State(shared): State<Arc<Shared>>,
    Query(query): Query<Token>,
    request: Request,
    next: Next,
) -> Response {
    let header = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    let given = header.or(query.token.as_deref()).unwrap_or_default();
    if request.uri().path().starts_with(OPEN) || same(given, &shared.token) {
        next.run(request).await
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

/// Compares every byte, so response time does not reveal how much of a guess was right.
fn same(given: &str, wanted: &str) -> bool {
    let pairs = given.bytes().zip(wanted.bytes());
    given.len() == wanted.len() && pairs.fold(0, |diff, (a, b)| diff | (a ^ b)) == 0
}

#[derive(Deserialize)]
struct Call {
    workspace: Option<String>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum Answer {
    Ok(Value),
    Error(ApiError),
}

async fn rpc(State(shared): State<Arc<Shared>>, Json(call): Json<Call>) -> Json<Answer> {
    let app = &shared.app;
    // Work already started must finish even if the browser gives up, such as a file being written.
    let work = {
        let app = app.clone();
        tokio::spawn(async move {
            app.call(call.workspace.as_deref(), &call.method, call.params)
                .await
        })
    };
    Json(match work.await {
        Ok(Ok(value)) => Answer::Ok(value),
        Ok(Err(error)) => Answer::Error(error),
        Err(error) => Answer::Error(ApiError::internal(error)),
    })
}

/// One JSON event per line.
async fn events(State(shared): State<Arc<Shared>>) -> Response {
    let events = shared.app.events();
    let lines = stream::unfold(events, |mut events| async move {
        let line = next_line(&mut events).await?;
        Some((Ok::<_, std::convert::Infallible>(line), events))
    });
    let kind = [(header::CONTENT_TYPE, "application/x-ndjson")];
    (kind, Body::from_stream(lines)).into_response()
}

async fn next_line(events: &mut Events) -> Option<Bytes> {
    let mut line = serde_json::to_vec(&events.next().await?).ok()?;
    line.push(b'\n');
    Some(line.into())
}

async fn blob(
    State(shared): State<Arc<Shared>>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Response {
    let Some(blob) = shared.app.blob(&name) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let range = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok());
    let reply = blob.reply(range);
    let mut response = Response::builder().status(reply.status);
    for (name, value) in reply.headers {
        response = response.header(name, value);
    }
    // The content type is text set by a foreign server and may not be valid in a header.
    response
        .body(Body::from(reply.body))
        .unwrap_or_else(|_| StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response())
}

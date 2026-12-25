//! Cửa HTTP tới `s1post-service`, để giao diện chạy được trong trình duyệt: lúc phát triển và lúc
//! chạy test giao diện.
//!
//! Ai gọi được cửa này thì đọc được mọi thứ trong app, nên nó chỉ nghe trên máy này, đòi một mã sinh
//! mới mỗi lần chạy, và từ chối tên miền lạ dù tên miền đó trỏ về 127.0.0.1.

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
use s1post_service::{ApiError, App, AppEvent, Envelope};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::broadcast::{Receiver, error::RecvError};
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};

/// Đủ cho một collection rất lớn dán vào để nhập.
const MAX_BODY: usize = 512 * 1024 * 1024;

/// Giống luật đặt cho cửa sổ Tauri, để test trong trình duyệt gặp đúng những gì bị chặn ở app thật.
/// CodeMirror tự chèn thẻ `<style>` nên style phải mở.
pub const POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
    img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' blob:; \
    connect-src 'self'; frame-src 'self' blob: data:; object-src 'none'; base-uri 'none'; \
    form-action 'none'";

pub struct Bridge {
    pub app: App,
    pub token: String,
    /// Thư mục giao diện đã build. Bỏ trống khi Vite phục vụ giao diện.
    pub dist: Option<PathBuf>,
}

struct Shared {
    app: App,
    token: String,
}

/// Mã 256 bit, không đoán được.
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

/// Trang web lạ có thể cho tên miền của nó trỏ về 127.0.0.1 để vượt qua luật cùng nguồn của trình
/// duyệt, nhưng header `Host` lúc đó vẫn là tên miền của nó.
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

/// Thẻ `<img>` và `<iframe>` không gửi được header, nên mã còn được nhận ở phần truy vấn.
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
    if same(given, &shared.token) {
        next.run(request).await
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

/// So hết mọi byte, để thời gian trả lời không cho biết đã đoán đúng tới đâu.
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
    // Trình duyệt bỏ ngang thì việc đang làm vẫn phải làm cho xong, ví dụ đang ghi file.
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

/// Mỗi dòng là một sự kiện dạng JSON.
async fn events(State(shared): State<Arc<Shared>>) -> Response {
    let events = shared.app.events();
    let lines = stream::unfold(events, |mut events| async move {
        let line = next_line(&mut events).await?;
        Some((Ok::<_, std::convert::Infallible>(line), events))
    });
    let kind = [(header::CONTENT_TYPE, "application/x-ndjson")];
    (kind, Body::from_stream(lines)).into_response()
}

async fn next_line(events: &mut Receiver<Envelope>) -> Option<Bytes> {
    let envelope = match events.recv().await {
        Ok(envelope) => envelope,
        Err(RecvError::Lagged(_)) => Envelope {
            workspace: None,
            event: AppEvent::Resync,
        },
        Err(RecvError::Closed) => return None,
    };
    let mut line = serde_json::to_vec(&envelope).ok()?;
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
    // Loại nội dung là chữ do server lạ đặt, có thể không ghi được vào header.
    response
        .body(Body::from(reply.body))
        .unwrap_or_else(|_| StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response())
}

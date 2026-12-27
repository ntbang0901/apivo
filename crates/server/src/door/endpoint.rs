//! Ba cách dựng một đường, ứng với ba loại khóa, và đoạn đường chung mọi lượt gọi phải đi.

use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    panic::AssertUnwindSafe,
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    extract::{Query, RawPathParams, Request},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{MethodFilter, on},
};
use futures_util::{FutureExt, StreamExt, future::BoxFuture};
use s1post_access::{Act, Caller, Need, Pass};
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Serialize, de::DeserializeOwned};

use super::{
    Call, Spot, Target,
    error::{ApiError, Trouble},
    limit::Bucket,
};
use crate::{account, app::App, config::TlsMode, log, random};

/// Địa chỉ của đầu kết nối, do phần nhận kết nối gắn vào mỗi lượt gọi.
#[derive(Clone, Copy, Debug)]
pub struct Peer(pub SocketAddr);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// Không khóa, kèm lý do.
    Open(&'static str),
    /// Có khóa hợp lệ là đủ: chỉ đụng thứ của chính người gọi.
    Session,
    Key(Act, Target),
}

type Work = BoxFuture<'static, Result<Response, Trouble>>;
type Run = Arc<dyn Fn(Call, Option<Caller>, Request) -> Work + Send + Sync>;

/// Kiểu nhận và trả, cho OpenAPI.
#[derive(Clone, Copy)]
pub struct Shape {
    pub takes_inline: fn(&mut SchemaGenerator) -> Schema,
    pub takes: fn(&mut SchemaGenerator) -> Schema,
    pub gives: fn(&mut SchemaGenerator) -> Schema,
}

impl Shape {
    fn of<P: JsonSchema, R: JsonSchema>() -> Self {
        Self {
            takes_inline: P::json_schema,
            takes: SchemaGenerator::subschema_for::<P>,
            gives: SchemaGenerator::subschema_for::<R>,
        }
    }
}

pub struct Endpoint {
    pub method: Method,
    pub path: &'static str,
    pub door: Door,
    pub says: &'static str,
    /// Trống ở đường nhận hay trả nội dung thô.
    pub shape: Option<Shape>,
    run: Run,
}

impl Endpoint {
    pub fn open<P, R, F, W>(
        method: Method,
        path: &'static str,
        why: &'static str,
        says: &'static str,
        work: F,
    ) -> Self
    where
        P: DeserializeOwned + JsonSchema + Send + 'static,
        R: Serialize + JsonSchema + 'static,
        F: Fn(Call, P) -> W + Clone + Send + Sync + 'static,
        W: Future<Output = Result<R, Trouble>> + Send + 'static,
    {
        let run: Run = Arc::new(move |call, _, request| {
            let work = work.clone();
            Box::pin(async move {
                let params = params(&call, request).await?;
                Ok(json(&work(call, params).await?))
            })
        });
        Self {
            method,
            path,
            door: Door::Open(why),
            says,
            shape: Some(Shape::of::<P, R>()),
            run,
        }
    }

    pub fn session<P, R, F, W>(
        method: Method,
        path: &'static str,
        says: &'static str,
        work: F,
    ) -> Self
    where
        P: DeserializeOwned + JsonSchema + Send + 'static,
        R: Serialize + JsonSchema + 'static,
        F: Fn(Call, Caller, P) -> W + Clone + Send + Sync + 'static,
        W: Future<Output = Result<R, Trouble>> + Send + 'static,
    {
        let run: Run = Arc::new(move |call, who, request| {
            let work = work.clone();
            Box::pin(async move {
                let who = who.ok_or_else(Trouble::unauthorized)?;
                let params = params(&call, request).await?;
                Ok(json(&work(call, who, params).await?))
            })
        });
        Self {
            method,
            path,
            door: Door::Session,
            says,
            shape: Some(Shape::of::<P, R>()),
            run,
        }
    }

    pub fn key<N, P, R, F, W>(
        method: Method,
        path: &'static str,
        target: Target,
        says: &'static str,
        work: F,
    ) -> Self
    where
        N: Need + Sync,
        P: DeserializeOwned + JsonSchema + Send + 'static,
        R: Serialize + JsonSchema + 'static,
        F: Fn(Call, Pass<N>, P) -> W + Clone + Send + Sync + 'static,
        W: Future<Output = Result<R, Trouble>> + Send + 'static,
    {
        let run: Run = Arc::new(move |call, _, request| {
            let work = work.clone();
            Box::pin(async move {
                // Hỏi khóa trước khi đọc thân: người lạ không bắt được server đọc 8 MB.
                let pass = gate::<N>(&call).await?;
                let params = params(&call, request).await?;
                Ok(json(&work(call, pass, params).await?))
            })
        });
        Self {
            method,
            path,
            door: Door::Key(N::ACT, target),
            says,
            shape: Some(Shape::of::<P, R>()),
            run,
        }
    }

    /// Đường nhận hay trả nội dung thô, vẫn khai khóa như thường.
    pub fn raw<N, F, W>(
        method: Method,
        path: &'static str,
        target: Target,
        says: &'static str,
        work: F,
    ) -> Self
    where
        N: Need + Sync,
        F: Fn(Call, Pass<N>, Request) -> W + Clone + Send + Sync + 'static,
        W: Future<Output = Result<Response, Trouble>> + Send + 'static,
    {
        let run: Run = Arc::new(move |call, _, request| {
            let work = work.clone();
            Box::pin(async move {
                let pass = gate::<N>(&call).await?;
                work(call, pass, request).await
            })
        });
        Self {
            method,
            path,
            door: Door::Key(N::ACT, target),
            says,
            shape: None,
            run,
        }
    }

    pub fn raw_open<F, W>(
        method: Method,
        path: &'static str,
        why: &'static str,
        says: &'static str,
        work: F,
    ) -> Self
    where
        F: Fn(Call) -> W + Clone + Send + Sync + 'static,
        W: Future<Output = Result<Response, Trouble>> + Send + 'static,
    {
        let run: Run = Arc::new(move |call, _, _| Box::pin(work.clone()(call)));
        Self {
            method,
            path,
            door: Door::Open(why),
            says,
            shape: None,
            run,
        }
    }
}

async fn gate<N: Need>(call: &Call) -> Result<Pass<N>, Trouble> {
    let spot = call.spot.clone();
    let refused = call
        .read(move |_, access, who| match spot.pass::<N>(access, who) {
            Err(Trouble::Api(error)) if error.code == s1post_wire::ErrorCode::Forbidden => {
                let error = explain(access, who, &spot, N::ACT, error)?;
                let team = account::team_of(access.db, &who.account)?;
                Ok(Err((who.account.clone(), team, Trouble::Api(error))))
            }
            Err(Trouble::Api(error)) => {
                let team = account::team_of(access.db, &who.account)?;
                Ok(Err((who.account.clone(), team, Trouble::Api(error))))
            }
            other => other.map(Ok),
        })
        .await?;
    refused.map_err(|(account, team, trouble)| {
        call.app.denied(call, &account, team);
        trouble
    })
}

/// Thấy mà không được làm: nói vì khóa bị giới hạn, hay ai cấp được quyền.
fn explain(
    access: &s1post_access::Access,
    who: &Caller,
    spot: &Spot,
    act: Act,
    error: ApiError,
) -> Result<ApiError, Trouble> {
    if who.limits != s1post_access::Limits::default() {
        let mut unlimited = who.clone();
        unlimited.limits = s1post_access::Limits::default();
        let on = match spot.target {
            Target::Item => s1post_access::On::Item(&spot.workspace, &spot.item),
            _ => s1post_access::On::Workspace(&spot.workspace),
        };
        let allowed = access
            .path(on)?
            .is_some_and(|path| s1post_access::allowed(&unlimited, &path).has(act));
        if allowed {
            let message = "khóa đang dùng bị giới hạn nên không làm được việc này";
            return Ok(ApiError::new(error.code, message));
        }
    }
    let mut error = error;
    let names = account::who_can_grant(access, &spot.workspace, who)?;
    error.detail = Some(serde_json::json!({ "askTo": names }));
    Ok(error)
}

const SLOWEST_BODY: Duration = Duration::from_secs(60);

/// Tham số đọc từ query với GET và DELETE, từ thân JSON với phần còn lại.
pub async fn params<P: DeserializeOwned>(call: &Call, request: Request) -> Result<P, Trouble> {
    if matches!(*request.method(), Method::GET | Method::DELETE) {
        return Query::<P>::try_from_uri(request.uri())
            .map(|query| query.0)
            .map_err(|error| Trouble::invalid(format!("tham số sai: {}", error.body_text())));
    }
    let limit = call.app.config.limits.push;
    let too_large = || Trouble::too_large("thân lượt gọi quá lớn, chia nhỏ rồi gửi lại");
    let declared = request
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok()?.parse::<usize>().ok());
    if declared.is_some_and(|size| size > limit) {
        drain(request.into_body(), limit).await;
        return Err(too_large());
    }
    let body = tokio::time::timeout(SLOWEST_BODY, to_bytes(request.into_body(), limit))
        .await
        .map_err(|_| Trouble::invalid("gửi thân quá chậm"))?
        .map_err(|error| match std::error::Error::source(&error) {
            Some(cause) if cause.to_string().contains("limit") => too_large(),
            _ => Trouble::invalid("không đọc được thân lượt gọi"),
        })?;
    let text: &[u8] = if body.is_empty() { b"{}" } else { &body };
    serde_json::from_slice(text)
        .map_err(|error| Trouble::invalid(format!("thân không đúng dạng: {error}")))
}

/// Đọc bỏ phần thân quá cỡ trước khi trả 413. Đóng kết nối khi còn thân chưa đọc thì máy khách đang
/// gửi bị ngắt ngang, chỉ thấy đứt mạng chứ không biết vì sao. Chỉ làm cho người đã qua cửa, và có
/// chặn trên.
pub async fn drain(body: Body, limit: usize) {
    let mut left = limit.saturating_mul(4);
    let mut pieces = body.into_data_stream();
    let reading = async {
        while let Some(Ok(piece)) = pieces.next().await {
            let Some(rest) = left.checked_sub(piece.len()) else {
                break;
            };
            left = rest;
        }
    };
    let _ = tokio::time::timeout(SLOWEST_BODY, reading).await;
}

pub fn json<R: Serialize>(answer: &R) -> Response {
    match serde_json::to_vec(answer) {
        Ok(body) => ([(header::CONTENT_TYPE, "application/json")], body).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Router của đúng những đường trong danh sách.
pub fn router(app: &Arc<App>, endpoints: Vec<Endpoint>) -> Router {
    let mut router = Router::new();
    for endpoint in endpoints {
        let endpoint = Arc::new(endpoint);
        let app = app.clone();
        let filter = MethodFilter::try_from(endpoint.method.clone())
            .unwrap_or_else(|_| panic!("phương thức lạ ở {}", endpoint.path));
        router = router.route(
            endpoint.path,
            on(filter, move |path: RawPathParams, request: Request| {
                let spot = spot(endpoint.door, &path, request.uri().query());
                dispatch(app.clone(), Some(endpoint.clone()), spot, request)
            }),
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

fn spot(door: Door, path: &RawPathParams, query: Option<&str>) -> Spot {
    let mut spot = spot_of(match door {
        Door::Key(_, target) => target,
        Door::Open(_) | Door::Session => Target::Server,
    });
    let asked: std::collections::HashMap<String, String> = query
        .and_then(|query| {
            let uri = format!("/?{query}").parse().ok()?;
            Query::try_from_uri(&uri).ok().map(|query| query.0)
        })
        .unwrap_or_default();
    spot.team = asked.get("team").cloned();
    spot.item = asked.get("item").cloned().unwrap_or_default();
    for (name, value) in path {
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
    let request_id = random::hex_id::<6>().unwrap_or_default();
    let route = endpoint.as_ref().map_or("?", |endpoint| endpoint.path);
    let ip = client_ip(&app, &request);
    let mut account = None;
    let done = AssertUnwindSafe(enter(
        &app,
        endpoint,
        spot,
        &request_id,
        ip,
        request,
        &mut account,
    ))
    .catch_unwind()
    .await
    .unwrap_or_else(|_| Err(Trouble::Internal("một lượt gọi bị panic".into())));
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
            s1post_wire::ErrorCode::Internal,
            "server gặp lỗi, xem log của server theo mã lượt gọi",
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

#[allow(clippy::too_many_arguments)]
async fn enter(
    app: &Arc<App>,
    endpoint: Option<Arc<Endpoint>>,
    spot: Spot,
    request_id: &str,
    ip: IpAddr,
    request: Request<Body>,
    account: &mut Option<String>,
) -> Result<Response, Trouble> {
    // Trang web lạ mở trong trình duyệt của người trong mạng không được gọi vào đây.
    if request.uri().path().starts_with("/api") && foreign_origin(app, request.headers()) {
        return Err(Trouble::forbidden(
            "trang web khác không được gọi server này",
        ));
    }
    let take = |bucket: Bucket| {
        app.rates
            .take(bucket, app.clock.now())
            .map_err(Trouble::too_many)
    };
    let mut call = Call {
        app: app.clone(),
        request_id: request_id.into(),
        ip,
        route: endpoint.as_ref().map_or("?", |endpoint| endpoint.path),
        spot,
        badge: None,
        hash: [0; 32],
    };
    let Some(endpoint) = endpoint else {
        take(Bucket::Address(ip))?;
        return Err(Trouble::not_found());
    };
    if let Door::Open(_) = endpoint.door {
        take(Bucket::Address(ip))?;
        return (endpoint.run)(call, None, request).await;
    }
    let found = match bearer(request.headers()) {
        Some(token) => {
            call.hash = account::token_hash(token);
            let found = call
                .read(|db, _, who| Ok((who.clone(), account::badge(db, &who.credential)?)))
                .await;
            match found {
                Err(Trouble::Api(error)) if error.code == s1post_wire::ErrorCode::Unauthorized => {
                    None
                }
                other => Some(other?),
            }
        }
        None => None,
    };
    // Khóa sai cũng tính lượt theo địa chỉ, kẻo dò khóa không tốn gì.
    let Some((who, badge)) = found else {
        take(Bucket::Address(ip))?;
        return Err(Trouble::unauthorized());
    };
    take(Bucket::Key(who.credential.clone()))?;
    *account = Some(who.account.clone());
    account::session::touch(app, &who.credential, &badge, ip).await;
    call.badge = Some(badge);
    (endpoint.run)(call, Some(who), request).await
}

/// Khóa chỉ nhận ở header: query và cookie dễ lọt vào log hay bị trang lạ gửi hộ.
fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then(|| token.trim())
        .filter(|token| !token.is_empty())
}

fn foreign_origin(app: &App, headers: &HeaderMap) -> bool {
    headers.get(header::ORIGIN).is_some_and(|origin| {
        origin.to_str().map_or(true, |origin| {
            Some(&crate::config::origin(origin)) != app.origin.get()
        })
    })
}

/// Chỉ sau proxy đã khai mới tin `X-Forwarded-For`, và lấy địa chỉ ngoài cùng bên phải không phải
/// của một proxy: mọi thứ bên trái nó do người gọi tự viết được.
fn client_ip(app: &App, request: &Request) -> IpAddr {
    let peer = request
        .extensions()
        .get::<Peer>()
        .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |peer| peer.0.ip());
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

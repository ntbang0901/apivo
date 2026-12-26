//! Token đã lấy của workspace: xem, chọn, làm mới, xóa.

mod store;

use std::sync::Arc;

use s1post_core::Scope;
use s1post_model::{Collection, Item, Node};
use s1post_oauth::{Jwt, KIND, Provider, Redirect};
use s1post_runner::{LOGIN_REQUEST, RunOptions, TokenInfo, Want};
use s1post_store::{AuthDoc, new_id};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    login::prepare,
    request::{Compose, defaults, plan::Plan, quiet::saved_requests, recorder::Recorder},
};
use crate::{
    ApiError, AppEvent, ErrorCode,
    ctx::Ctx,
    network,
    route::{Nothing, Route},
};
use store::{Sealed, open, put};
pub(crate) use store::{SpaceTokens, TokenView, add};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("token.status", status),
        Route::new("token.list", list),
        Route::new("token.details", details),
        Route::new("token.reveal", reveal),
        Route::new("token.use", choose),
        Route::new("token.refresh", refresh),
        Route::new("token.remove", remove),
        Route::new("token.discover", discover),
    ]
}

#[derive(Deserialize, TS)]
struct TokenFor {
    /// Chỉ phần xác thực, chỗ đứng và môi trường của nó được dùng.
    request: Compose,
}

/// Request này có token để gửi chưa. Không gọi mạng.
#[derive(Default, Serialize, TS)]
struct TokenStatus {
    /// Cùng cách lấy, cái đang dùng có `active`.
    tokens: Vec<TokenView>,
    /// Vì sao chưa lấy token được.
    problem: Option<String>,
    /// Các biến chưa có giá trị.
    missing: Vec<String>,
    /// App tự nghe được câu trả lời ở địa chỉ callback đang điền.
    listens: bool,
}

async fn status(ctx: Ctx, params: TokenFor) -> Result<TokenStatus, ApiError> {
    let prepared = match prepare(&ctx, &params.request, "").await {
        Ok(prepared) => prepared,
        Err(error) if error.code == ErrorCode::Refused => {
            return Ok(TokenStatus {
                problem: Some(error.message),
                ..TokenStatus::default()
            });
        }
        Err(error) => return Err(error),
    };
    let mut status = TokenStatus::default();
    let info = match (&prepared.config, prepared.auth.kind.as_str()) {
        (Some(config), _) => {
            let redirect = Redirect::read(config.redirect_uri.as_deref());
            status.listens = matches!(redirect, Ok(Redirect::Local { .. }));
            let problem = config.check().err().or(redirect.err());
            status.problem = problem.map(|error| error.to_string());
            Some(TokenInfo::of(config))
        }
        (None, LOGIN_REQUEST) => {
            match TokenInfo::of_login(&prepared.auth, "", &prepared.plan.environment) {
                Ok(info) => Some(info),
                Err(reason) => {
                    status.problem = Some(reason);
                    None
                }
            }
        }
        _ => None,
    };
    if let Some(info) = info {
        let rows = ctx.db().tokens(&ctx.space()?.id)?;
        let same = rows.into_iter().filter(|row| row.config == info.key);
        status.tokens = same.map(TokenView::from).collect();
    }
    status.missing = prepared.missing;
    Ok(status)
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<TokenView>, ApiError> {
    let rows = ctx.db().tokens(&ctx.space()?.id)?;
    Ok(rows.into_iter().map(TokenView::from).collect())
}

#[derive(Deserialize, TS)]
struct TokenOf {
    id: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct TokenDetails {
    token: TokenView,
    /// Phần đọc được khi token là JWT.
    access: Option<JwtView>,
    id_token: Option<JwtView>,
}

#[derive(Serialize, TS)]
struct JwtView {
    header: Value,
    claims: Value,
}

impl JwtView {
    fn of(token: &str) -> Option<Self> {
        let Jwt { header, claims } = Jwt::decode(token)?;
        Some(Self {
            header: Value::Object(header),
            claims: Value::Object(claims),
        })
    }
}

async fn details(ctx: Ctx, params: TokenOf) -> Result<TokenDetails, ApiError> {
    let (token, sealed) = find(&ctx, &params.id)?;
    Ok(TokenDetails {
        token,
        access: JwtView::of(&sealed.token.access),
        id_token: sealed.token.id.as_deref().and_then(JwtView::of),
    })
}

/// Giá trị thật, chỉ xin khi người dùng bấm hiện hoặc sao chép.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct TokenValues {
    access: String,
    id_token: Option<String>,
    refresh: Option<String>,
}

async fn reveal(ctx: Ctx, params: TokenOf) -> Result<TokenValues, ApiError> {
    let (_, sealed) = find(&ctx, &params.id)?;
    Ok(TokenValues {
        access: sealed.token.access,
        id_token: sealed.token.id,
        refresh: sealed.token.refresh,
    })
}

fn find(ctx: &Ctx, id: &str) -> Result<(TokenView, Sealed), ApiError> {
    let space = &ctx.space()?.id;
    let gone = || ApiError::not_found("token này không còn trong danh sách");
    let row = ctx.db().token(space, id)?.ok_or_else(gone)?;
    let sealed = open(&ctx.app, space, id)?
        .ok_or_else(|| ApiError::refused("không đọc được token đã lưu. Hãy xóa nó rồi lấy lại"))?;
    Ok((row.into(), sealed))
}

async fn choose(ctx: Ctx, params: TokenOf) -> Result<(), ApiError> {
    ctx.db().use_token(&ctx.space()?.id, &params.id)?;
    ctx.emit(AppEvent::TokensChanged);
    Ok(())
}

#[derive(Deserialize, TS)]
struct RemoveTokens {
    ids: Vec<String>,
}

async fn remove(ctx: Ctx, params: RemoveTokens) -> Result<(), ApiError> {
    let space = &ctx.space()?.id;
    for id in &params.ids {
        ctx.db().remove_token(space, id)?;
    }
    ctx.emit(AppEvent::TokensChanged);
    Ok(())
}

/// Lấy token mới mà không cần mở request nào.
async fn refresh(ctx: Ctx, params: TokenOf) -> Result<TokenView, ApiError> {
    let space = ctx.space()?.id.clone();
    let row = ctx.db().token(&space, &params.id)?;
    let (view, sealed) = find(&ctx, &params.id)?;
    let (Some(row), Some(config)) = (row, sealed.config) else {
        return Err(ApiError::refused(
            "token này lấy từ request đăng nhập. Xóa nó đi thì lần gửi sau app tự chạy lại request đó",
        ));
    };
    if !view.facts.can_refresh {
        return Err(ApiError::refused(
            "nhà cung cấp không đưa refresh token nên không làm mới được. Hãy đăng nhập lại",
        ));
    }
    let plan = lone_plan(&ctx, &view.facts.name);
    let settings = ctx.app.settings();
    let options = RunOptions {
        limits: network::limits(&settings),
        settings: defaults(&settings),
        ..RunOptions::default()
    };
    let recorder = Arc::new(Recorder::new(ctx.clone(), Some(new_id()), &plan));
    let runner = ctx.space()?.runner(&ctx.app)?;
    let desk = runner
        .desk(&plan.collection, &plan.target, &options, recorder)
        .ok_or_else(|| ApiError::internal("không dựng được nơi lấy token"))?;
    let refused = |error: s1post_runner::TokenError| ApiError::refused(error.to_string());
    if view.active {
        let old = sealed.token.value(config.uses_id_token).unwrap_or_default();
        let want = Want::OtherThan(old.to_owned());
        desk.obtain(&config, want).await.map_err(refused)?;
        return Ok(find(&ctx, &params.id)?.0);
    }
    let token = match sealed.token.refresh {
        Some(_) => desk.refresh(&config, &sealed.token).await,
        None => desk.fetch(&config).await,
    };
    let info = TokenInfo {
        name: view.facts.name,
        ..TokenInfo::of(&config)
    };
    let used = ctx.db().active_token(&space, &row.config)?;
    let mut renewed = put(
        &ctx.app,
        &space,
        Some(row.id),
        &info,
        &token.map_err(refused)?,
    )?;
    // Làm mới một token để dành thì không được đổi token đang dùng.
    if let Some(used) = used {
        ctx.db().use_token(&space, &used.id)?;
        renewed.active = false;
    }
    Ok(renewed)
}

/// Một lần gửi không gắn với request nào, để việc lấy token vẫn hiện trong console.
fn lone_plan(ctx: &Ctx, name: &str) -> Plan {
    let target = new_id();
    let item = Item {
        id: Some(target.clone()),
        name: name.to_owned(),
        ..Item::default()
    };
    Plan {
        collection: Collection {
            nodes: vec![Node::Item(Box::new(item))],
            ..Collection::default()
        },
        target,
        name: name.to_owned(),
        environment: Scope::default(),
        globals: Scope::default(),
        variables: Scope::default(),
        timeout: None,
        saved_requests: saved_requests(ctx, None),
    }
}

#[derive(Deserialize, TS)]
struct Discover {
    request: Compose,
    /// Địa chỉ gốc của nhà cung cấp, hoặc cả địa chỉ `.well-known`. Được chứa biến.
    address: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ProviderView {
    auth_url: Option<String>,
    token_url: Option<String>,
    device_url: Option<String>,
    scopes: Vec<String>,
    wants_client_in_body: bool,
}

const ADDRESS: &str = "address";

async fn discover(ctx: Ctx, params: Discover) -> Result<ProviderView, ApiError> {
    let mut request = params.request;
    let mut auth = AuthDoc {
        kind: KIND.into(),
        ..AuthDoc::default()
    };
    auth.params.insert(ADDRESS.into(), params.address.into());
    request.doc.auth = Some(auth);
    let prepared = prepare(&ctx, &request, &new_id()).await?;
    let address = prepared.auth.text(ADDRESS).unwrap_or_default();
    let refused = |error: String| ApiError::refused(error);
    let ask = Provider::request(&address).map_err(|error| refused(error.to_string()))?;
    let answer = prepared.desk.send(ask, &[]).await;
    let answer = answer.map_err(|error| refused(error.to_string()))?;
    let found = Provider::read(answer.response()).map_err(|error| refused(error.to_string()))?;
    Ok(ProviderView {
        auth_url: found.auth_url,
        token_url: found.token_url,
        device_url: found.device_url,
        scopes: found.scopes,
        wants_client_in_body: found.wants_client_in_body,
    })
}

//! The workspace's fetched tokens: view, choose, refresh, delete.

mod store;

use std::{collections::HashMap, sync::Arc};

use s1post_auth::AwsLogin;
use s1post_core::{Auth, Scope};
use s1post_model::{Collection, Item, Node};
use s1post_oauth::{Jwt, KIND, Provider, Redirect, Token};
use s1post_runner::{AWS_V4, Desk, LOGIN_REQUEST, RunOptions, TokenError, TokenInfo, Want};
use s1post_store::{AuthDoc, new_id};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    login::prepare,
    request::{Compose, defaults, plan::Plan, recorder::Recorder},
    vault::{Owner, RunVault},
};
use crate::{
    ApiError, AppEvent, ErrorCode,
    ctx::Ctx,
    network,
    route::{Nothing, Route},
};
use store::{Sealed, TokenFrom, open, replace};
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
    /// Only its auth, location and environment are used.
    request: Compose,
}

/// Whether this request has a token to send. No network.
#[derive(Default, Serialize, TS)]
struct TokenStatus {
    /// Same method; the one in use has `active`.
    tokens: Vec<TokenView>,
    /// Why a token cannot be fetched yet.
    problem: Option<String>,
    /// Variables without a value.
    missing: Vec<String>,
    /// The app can receive the answer at the callback address entered.
    listens: bool,
    /// Set when AWS keys come from a local profile.
    profile: Option<ProfileStatus>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ProfileStatus {
    /// Keys are exchanged from a sign-in session, not written in the file.
    needs_login: bool,
    region: Option<String>,
    /// How long the existing AWS CLI session lasts.
    cli_until: Option<i64>,
}

async fn status(ctx: Ctx, params: TokenFor) -> Result<TokenStatus, ApiError> {
    let prepared = match prepare(&ctx, &params.request, None).await {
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
        (None, AWS_V4) => match aws_status(&prepared.desk, &prepared.auth) {
            Ok(None) => None,
            Ok(Some((profile, info))) => {
                status.profile = Some(profile);
                info
            }
            Err(reason) => {
                status.problem = Some(reason);
                None
            }
        },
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

/// `None` when keys are typed.
fn aws_status(
    desk: &Desk,
    auth: &Auth,
) -> Result<Option<(ProfileStatus, Option<TokenInfo>)>, String> {
    let Some(name) = desk.aws_profile(auth) else {
        return Ok(None);
    };
    let reason = |error: TokenError| error.reason().to_owned();
    Ok(Some(match desk.aws_login(&name).map_err(reason)? {
        AwsLogin::Keys(keys) => {
            let status = ProfileStatus {
                needs_login: false,
                region: keys.region,
                cli_until: None,
            };
            (status, None)
        }
        AwsLogin::Sso(sso) => {
            let status = ProfileStatus {
                needs_login: true,
                cli_until: desk.cli_session(&sso).map(|session| session.expires_at),
                region: sso.region.clone(),
            };
            (status, Some(TokenInfo::of_aws(&sso)))
        }
    }))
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
    /// The readable part when the token is a JWT.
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

/// The real value, asked only when the user reveals or copies.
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
    let gone = || ApiError::not_found("this token is no longer in the list");
    let row = ctx.db().token(space, id)?.ok_or_else(gone)?;
    let sealed = open(&ctx.app, space, id)?.ok_or_else(|| {
        ApiError::refused("could not read the stored token. Delete it and get a new one")
    })?;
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

/// Gets a new token without opening any request.
async fn refresh(ctx: Ctx, params: TokenOf) -> Result<TokenView, ApiError> {
    let id = params.id;
    let (view, sealed) = find(&ctx, &id)?;
    let from_request = || {
        ApiError::refused(match view.facts.from {
            TokenFrom::Request { .. } => {
                "this token comes from a login request. After you delete it, the app runs that request again on the next send"
            }
            _ => {
                "a vault secret went through a function before being used to get this token, so the app did not keep how to get it. Send the request again and the app gets a new token"
            }
        })
    };
    if sealed.config.is_none() && sealed.portal.is_none() {
        return Err(from_request());
    }
    if !view.facts.can_refresh {
        return Err(ApiError::refused(
            "the provider gave no refresh token, so this one cannot be refreshed. Sign in again",
        ));
    }
    let plan = lone_plan(&view.facts.name);
    let settings = ctx.app.settings();
    let options = RunOptions {
        limits: network::limits(&settings),
        settings: defaults(&settings),
        ..RunOptions::default()
    };
    let recorder = Arc::new(Recorder::new(ctx.clone(), Some(new_id()), &plan));
    let runner = ctx.space()?.runner(&ctx.app)?;
    let mut desk = runner
        .desk(&plan.collection, &plan.target, &options, recorder)
        .ok_or_else(|| ApiError::internal("could not set up the token request"))?;
    let refused = |error: TokenError| ApiError::refused(error.to_string());
    if let Some(portal) = sealed.portal {
        let info = TokenInfo {
            name: view.facts.name.clone(),
            ..TokenInfo::of_portal(portal.clone())
        };
        if view.active {
            let old = sealed.token.access;
            let renewed = desk.aws_renew(info, move |token| token.access != old).await;
            renewed.map_err(refused)?;
            return Ok(find(&ctx, &id)?.0);
        }
        let token = desk.aws_refresh(&portal, &sealed.token).await;
        return renew(&ctx, &id, view.facts.name, info, &token.map_err(refused)?);
    }
    let config = sealed.config.ok_or_else(from_request)?;
    let vault = RunVault::new(&ctx, plan.owner.clone(), &plan.collection);
    let config = desk.refill(*config, &vault).await.map_err(refused)?;
    if view.active {
        let old = sealed.token.value(config.uses_id_token).unwrap_or_default();
        let want = Want::OtherThan(old.to_owned());
        desk.obtain(&config, want).await.map_err(refused)?;
        return Ok(find(&ctx, &id)?.0);
    }
    let token = match sealed.token.refresh {
        Some(_) => desk.refresh(&config, &sealed.token).await,
        None => desk.fetch(&config).await,
    };
    let info = desk.info(&config);
    renew(&ctx, &id, view.facts.name, info, &token.map_err(refused)?)
}

/// Writes a refreshed token back to the same row.
fn renew(
    ctx: &Ctx,
    id: &str,
    name: String,
    info: TokenInfo,
    token: &Token,
) -> Result<TokenView, ApiError> {
    replace(
        &ctx.app,
        &ctx.space()?.id,
        id,
        &TokenInfo { name, ..info },
        token,
    )?;
    Ok(find(ctx, id)?.0)
}

/// A send tied to no request, so fetching a token still shows in the console.
fn lone_plan(name: &str) -> Plan {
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
        owner: Owner {
            id: target.clone(),
            name: name.to_owned(),
            single: true,
        },
        saved_scripts: None,
        target,
        name: name.to_owned(),
        environment: Scope::default(),
        globals: Scope::default(),
        variables: Scope::default(),
        timeout: None,
        answers: HashMap::new(),
        chosen: None,
    }
}

#[derive(Deserialize, TS)]
struct Discover {
    request: Compose,
    /// The provider's base address, or its full `.well-known` address. May hold variables.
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
    let prepared = prepare(&ctx, &request, Some(&new_id())).await?;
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

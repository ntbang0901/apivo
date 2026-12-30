//! The signed-in account on a server: what it may look after, and its devices.

use apivo_remote::Remote;
use apivo_wire::{Me, SessionInfo};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use super::{ServerId, connect, failure};
use crate::{ApiError, ctx::Ctx, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("remote.account", account),
        Route::new("remote.confirm", confirm),
        Route::new("remote.sessions", sessions),
        Route::new("remote.endSession", end_session),
        Route::new("remote.endOtherSessions", end_others),
        Route::new("remote.setEmail", set_email),
    ]
}

pub(super) fn signed(ctx: &Ctx, server: &str) -> Result<Remote, ApiError> {
    Ok(connect(&ctx.app, server)?.0)
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ServerAccount {
    login: String,
    name: String,
    /// `owner`, `teamManager`, `admin`, `developer` or empty.
    role: String,
    /// Looks after people, keys and the audit log. The server refuses the rest anyway.
    manages: bool,
    two_factor: bool,
    /// Recovery codes not used yet.
    recovery_left: u32,
    /// Where a link goes when the password is forgotten.
    email: Option<String>,
    /// The server has a mail server to send it through.
    sends_mail: bool,
}

fn role_of(me: &Me) -> &str {
    if me.roles.iter().any(|one| one.scope == "server") {
        return "owner";
    }
    let team = me.roles.iter().find(|one| one.scope == "team");
    team.map_or("", |one| one.role.as_str())
}

async fn account(ctx: Ctx, params: ServerId) -> Result<ServerAccount, ApiError> {
    let remote = signed(&ctx, &params.server)?;
    let me: Me = remote.get("/api/v1/me").await.map_err(failure)?;
    let sends_mail = remote.hello().await.map_err(failure)?.password_mail;
    let role = role_of(&me).to_owned();
    Ok(ServerAccount {
        manages: matches!(role.as_str(), "owner" | "teamManager" | "admin"),
        login: me.account.login.unwrap_or_default(),
        name: me.account.name,
        role,
        two_factor: me.two_factor,
        recovery_left: me.recovery_left,
        email: me.account.email,
        sends_mail,
    })
}

#[derive(Deserialize, TS)]
struct SetEmail {
    server: String,
    /// Empty to remove it.
    email: String,
}

async fn set_email(ctx: Ctx, params: SetEmail) -> Result<(), ApiError> {
    let body = json!({ "email": params.email });
    let _: Value = signed(&ctx, &params.server)?
        .patch("/api/v1/me/email", &body)
        .await
        .map_err(failure)?;
    Ok(())
}

#[derive(Deserialize, TS)]
struct ConfirmPassword {
    server: String,
    password: String,
}

async fn confirm(ctx: Ctx, params: ConfirmPassword) -> Result<(), ApiError> {
    let body = json!({ "password": params.password });
    let _: Value = signed(&ctx, &params.server)?
        .post("/api/v1/me/confirm", &body)
        .await
        .map_err(failure)?;
    Ok(())
}

async fn sessions(ctx: Ctx, params: ServerId) -> Result<Vec<SessionInfo>, ApiError> {
    signed(&ctx, &params.server)?
        .get("/api/v1/sessions")
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
struct EndSession {
    server: String,
    session: String,
}

async fn end_session(ctx: Ctx, params: EndSession) -> Result<(), ApiError> {
    let path = format!("/api/v1/sessions/{}", super::encode(&params.session));
    let _: Value = signed(&ctx, &params.server)?
        .delete(&path)
        .await
        .map_err(failure)?;
    Ok(())
}

#[derive(Serialize, Deserialize, TS)]
struct Ended {
    #[ts(type = "number")]
    revoked: i64,
}

async fn end_others(ctx: Ctx, params: ServerId) -> Result<Ended, ApiError> {
    signed(&ctx, &params.server)?
        .post("/api/v1/sessions/revoke-others", &json!({}))
        .await
        .map_err(failure)
}

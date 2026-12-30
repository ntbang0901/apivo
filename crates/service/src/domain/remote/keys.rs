//! API keys on a server: one's own, and the team's for someone who looks after them.

use apivo_wire::{KeyInfo, KeyLimits, NewKey};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use super::{ServerId, account::signed, encode, failure};
use crate::{ApiError, ctx::Ctx, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("remote.keys", list),
        Route::new("remote.newKey", create),
        Route::new("remote.changeKey", change),
        Route::new("remote.rotateKey", rotate),
        Route::new("remote.revokeKeys", revoke),
        Route::new("remote.keyPolicy", policy),
        Route::new("remote.setKeyPolicy", set_policy),
    ]
}

#[derive(Deserialize, TS)]
struct ListKeys {
    server: String,
    /// Every key of the team rather than one's own.
    team: bool,
}

async fn list(ctx: Ctx, params: ListKeys) -> Result<Vec<KeyInfo>, ApiError> {
    let scope = if params.team { "team" } else { "mine" };
    signed(&ctx, &params.server)?
        .get(&format!("/api/v1/keys?scope={scope}"))
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
struct CreateKey {
    server: String,
    name: String,
    limits: KeyLimits,
    /// `null`: it never expires.
    #[ts(type = "number | null")]
    days: Option<i64>,
    /// A service account of the team to own the key.
    service: Option<String>,
}

/// The token goes from the server to the screen and nowhere else.
async fn create(ctx: Ctx, params: CreateKey) -> Result<NewKey, ApiError> {
    let mut body = json!({ "name": params.name, "limits": params.limits, "days": params.days });
    if let Some(service) = params.service {
        body["forService"] = service.into();
    }
    signed(&ctx, &params.server)?
        .post("/api/v1/keys", &body)
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ChangeKey {
    server: String,
    key: String,
    name: Option<String>,
    off: Option<bool>,
}

async fn change(ctx: Ctx, params: ChangeKey) -> Result<KeyInfo, ApiError> {
    let path = format!("/api/v1/keys/{}", encode(&params.key));
    let body = json!({ "name": params.name, "off": params.off });
    signed(&ctx, &params.server)?
        .patch(&path, &body)
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
struct RotateKey {
    server: String,
    key: String,
    /// How long the old token keeps working.
    #[ts(type = "number")]
    grace_hours: i64,
}

async fn rotate(ctx: Ctx, params: RotateKey) -> Result<NewKey, ApiError> {
    let path = format!("/api/v1/keys/{}/rotate", encode(&params.key));
    signed(&ctx, &params.server)?
        .post(&path, &json!({ "graceHours": params.grace_hours }))
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
struct RevokeKeys {
    server: String,
    ids: Vec<String>,
    all: bool,
    /// The word the person typed. Revoking all needs `revoke`.
    confirm: String,
}

#[derive(Serialize, Deserialize, TS)]
struct Revoked {
    #[ts(type = "number")]
    revoked: i64,
}

async fn revoke(ctx: Ctx, params: RevokeKeys) -> Result<Revoked, ApiError> {
    let body = json!({ "ids": params.ids, "all": params.all, "confirm": params.confirm });
    signed(&ctx, &params.server)?
        .post("/api/v1/keys/revoke", &body)
        .await
        .map_err(failure)
}

#[derive(Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
struct KeyPolicy {
    /// `null`: no limit.
    #[ts(type = "number | null")]
    max_days: Option<i64>,
}

const POLICY: &str = "/api/v1/team/key-policy";

async fn policy(ctx: Ctx, params: ServerId) -> Result<KeyPolicy, ApiError> {
    signed(&ctx, &params.server)?
        .get(POLICY)
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
struct SetKeyPolicy {
    server: String,
    #[ts(type = "number | null")]
    max_days: Option<i64>,
}

async fn set_policy(ctx: Ctx, params: SetKeyPolicy) -> Result<KeyPolicy, ApiError> {
    let body: Value = json!({ "maxDays": params.max_days });
    signed(&ctx, &params.server)?
        .patch(POLICY, &body)
        .await
        .map_err(failure)
}

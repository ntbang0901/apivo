//! Service accounts on a server: the accounts pipelines sign in as.

use apivo_wire::{KeyInfo, ServiceAccount};
use serde::Deserialize;
use serde_json::{Value, json};
use ts_rs::TS;

use super::{ServerId, account::signed, encode, failure};
use crate::{ApiError, ctx::Ctx, route::Route};

const ALL: &str = "/api/v1/service-accounts";

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("remote.services", list),
        Route::new("remote.addService", add),
        Route::new("remote.changeService", change),
        Route::new("remote.removeService", remove),
        Route::new("remote.serviceKeys", keys),
    ]
}

async fn list(ctx: Ctx, params: ServerId) -> Result<Vec<ServiceAccount>, ApiError> {
    signed(&ctx, &params.server)?
        .get(ALL)
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct AddService {
    server: String,
    name: String,
    /// `developer` on the team, or `viewer`, `editor` or `admin` with `workspace`.
    role: String,
    workspace: Option<String>,
    /// One collection of the workspace, for `viewer` or `editor`.
    root: Option<String>,
}

async fn add(ctx: Ctx, params: AddService) -> Result<ServiceAccount, ApiError> {
    let body = json!({ "name": params.name, "role": params.role,
                       "workspace": params.workspace, "root": params.root });
    signed(&ctx, &params.server)?
        .post(ALL, &body)
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ChangeService {
    server: String,
    service: String,
    name: Option<String>,
    role: Option<String>,
    workspace: Option<String>,
    root: Option<String>,
    active: Option<bool>,
}

async fn change(ctx: Ctx, params: ChangeService) -> Result<ServiceAccount, ApiError> {
    let path = format!("{ALL}/{}", encode(&params.service));
    let body = json!({ "name": params.name, "role": params.role, "active": params.active,
                       "workspace": params.workspace, "root": params.root });
    signed(&ctx, &params.server)?
        .patch(&path, &body)
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
struct OneService {
    server: String,
    service: String,
}

async fn remove(ctx: Ctx, params: OneService) -> Result<(), ApiError> {
    let path = format!("{ALL}/{}", encode(&params.service));
    signed(&ctx, &params.server)?
        .delete::<Value>(&path)
        .await
        .map_err(failure)?;
    Ok(())
}

async fn keys(ctx: Ctx, params: OneService) -> Result<Vec<KeyInfo>, ApiError> {
    let path = format!("{ALL}/{}/keys", encode(&params.service));
    signed(&ctx, &params.server)?
        .get(&path)
        .await
        .map_err(failure)
}

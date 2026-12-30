//! The people of a server, as someone looking after it manages them.

use apivo_wire::{CollectionName, Invitation, Members, Overview, WorkspacePeople};
use serde::Deserialize;
use serde_json::{Value, json};
use ts_rs::TS;

use super::{ServerId, account::signed, encode, failure};
use crate::{ApiError, ctx::Ctx, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("remote.overview", overview),
        Route::new("remote.members", members),
        Route::new("remote.addMember", add),
        Route::new("remote.changeMember", change),
        Route::new("remote.memberCode", code),
        Route::new("remote.people", people),
        Route::new("remote.setPerson", set_person),
        Route::new("remote.collections", collections),
    ]
}

/// `null` when the server is older than this app and has nothing to say yet.
async fn overview(ctx: Ctx, params: ServerId) -> Result<Option<Overview>, ApiError> {
    match signed(&ctx, &params.server)?.get("/api/v1/overview").await {
        Ok(found) => Ok(Some(found)),
        Err(apivo_remote::RemoteError::Refused(error))
            if error.code == apivo_wire::ErrorCode::NotFound =>
        {
            Ok(None)
        }
        Err(error) => Err(failure(error)),
    }
}

/// Empty when the server is older than this app: a key is then not narrowed past its workspace.
async fn collections(ctx: Ctx, params: ServerWorkspace) -> Result<Vec<CollectionName>, ApiError> {
    let path = format!(
        "/api/v1/workspaces/{}/collections",
        encode(&params.workspace)
    );
    match signed(&ctx, &params.server)?.get(&path).await {
        Ok(found) => Ok(found),
        Err(apivo_remote::RemoteError::Refused(error))
            if error.code == apivo_wire::ErrorCode::NotFound =>
        {
            Ok(vec![])
        }
        Err(error) => Err(failure(error)),
    }
}

async fn members(ctx: Ctx, params: ServerId) -> Result<Members, ApiError> {
    signed(&ctx, &params.server)?
        .get("/api/v1/members")
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct AddMember {
    server: String,
    login: String,
    name: Option<String>,
    role: String,
}

async fn add(ctx: Ctx, params: AddMember) -> Result<Invitation, ApiError> {
    let body = json!({ "login": params.login, "name": params.name, "role": params.role });
    signed(&ctx, &params.server)?
        .post("/api/v1/members", &body)
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ChangeMember {
    server: String,
    member: String,
    role: Option<String>,
    active: Option<bool>,
}

async fn change(ctx: Ctx, params: ChangeMember) -> Result<(), ApiError> {
    let path = format!("/api/v1/members/{}", encode(&params.member));
    let body = json!({ "role": params.role, "active": params.active });
    let _: Value = signed(&ctx, &params.server)?
        .patch(&path, &body)
        .await
        .map_err(failure)?;
    Ok(())
}

#[derive(Deserialize, TS)]
struct ServerMember {
    server: String,
    member: String,
}

async fn code(ctx: Ctx, params: ServerMember) -> Result<Invitation, ApiError> {
    let path = format!("/api/v1/members/{}/code", encode(&params.member));
    signed(&ctx, &params.server)?
        .post(&path, &json!({}))
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
struct ServerWorkspace {
    server: String,
    workspace: String,
}

async fn people(ctx: Ctx, params: ServerWorkspace) -> Result<WorkspacePeople, ApiError> {
    let path = format!("/api/v1/workspaces/{}/people", encode(&params.workspace));
    signed(&ctx, &params.server)?
        .get(&path)
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
struct SetPerson {
    server: String,
    workspace: String,
    member: String,
    /// Empty takes the role away.
    role: String,
}

async fn set_person(ctx: Ctx, params: SetPerson) -> Result<(), ApiError> {
    let path = format!(
        "/api/v1/workspaces/{}/people/{}",
        encode(&params.workspace),
        encode(&params.member)
    );
    let _: Value = signed(&ctx, &params.server)?
        .patch(&path, &json!({ "role": params.role }))
        .await
        .map_err(failure)?;
    Ok(())
}

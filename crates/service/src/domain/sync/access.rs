//! Who on the server can open the workspace connected to it.

use apivo_remote::OpenTo;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    domain::remote::{connect, failure},
    route::{Nothing, Route},
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("sync.access", read),
        Route::new("sync.setAccess", change),
    ]
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Sharing {
    /// Everyone on the server can change it.
    TeamEdit,
    /// Everyone on the server can read it.
    TeamView,
    /// Its creator, and those who manage the server.
    Private,
}

impl From<Sharing> for OpenTo {
    fn from(sharing: Sharing) -> Self {
        match sharing {
            Sharing::TeamEdit => Self::TeamEditing,
            Sharing::TeamView => Self::TeamReading,
            Sharing::Private => Self::Nobody,
        }
    }
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct Shared {
    access: Sharing,
    can_change: bool,
}

fn shared(found: &apivo_wire::WorkspaceInfo) -> Shared {
    Shared {
        access: match OpenTo::of(found) {
            OpenTo::TeamEditing => Sharing::TeamEdit,
            OpenTo::TeamReading => Sharing::TeamView,
            OpenTo::Nobody => Sharing::Private,
        },
        can_change: found.can.iter().any(|act| act == "settings"),
    }
}

/// The server and workspace the open one is connected to.
fn linked(ctx: &Ctx) -> Result<Option<(String, String)>, ApiError> {
    let link = ctx.db().sync_link(&ctx.space()?.id)?;
    Ok(link.map(|link| (link.remote, link.remote_workspace)))
}

/// `null` when the workspace is not connected.
async fn read(ctx: Ctx, _: Nothing) -> Result<Option<Shared>, ApiError> {
    let Some((server, workspace)) = linked(&ctx)? else {
        return Ok(None);
    };
    let (remote, _) = connect(&ctx.app, &server)?;
    let found = remote.workspace(&workspace).await.map_err(failure)?;
    Ok(Some(shared(&found)))
}

#[derive(Deserialize, TS)]
struct ChangeSharing {
    access: Sharing,
}

async fn change(ctx: Ctx, params: ChangeSharing) -> Result<Shared, ApiError> {
    let Some((server, workspace)) = linked(&ctx)? else {
        return Err(ApiError::refused(
            "this workspace is not connected to a server",
        ));
    };
    let (remote, _) = connect(&ctx.app, &server)?;
    let found = remote
        .open_workspace(&workspace, params.access.into())
        .await
        .map_err(failure)?;
    Ok(shared(&found))
}

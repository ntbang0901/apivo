//! Looking after a server: how it is doing, what it keeps and its backups.

use std::time::Duration;

use apivo_remote::{Remote, RemoteError};
use apivo_wire::{BackupFile, ErrorCode, ServerSettings, ServerStatus};
use serde::Deserialize;
use serde_json::{Map, json};
use ts_rs::TS;

use super::{ServerId, account::signed, failure};
use crate::{ApiError, ctx::Ctx, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("remote.upkeep", status),
        Route::new("remote.upkeepSettings", settings),
        Route::new("remote.setUpkeepSettings", change),
        Route::new("remote.backUp", back_up),
    ]
}

const SETTINGS: &str = "/api/v1/server/settings";

/// `null` when the server is older than this app and cannot say.
async fn status(ctx: Ctx, params: ServerId) -> Result<Option<ServerStatus>, ApiError> {
    match signed(&ctx, &params.server)?
        .get("/api/v1/server/status")
        .await
    {
        Ok(found) => Ok(Some(found)),
        Err(error) if is_missing(&error) => Ok(None),
        Err(error) => Err(failure(error)),
    }
}

pub(super) fn is_missing(error: &RemoteError) -> bool {
    matches!(error, RemoteError::Refused(error) if error.code == ErrorCode::NotFound)
}

async fn settings(ctx: Ctx, params: ServerId) -> Result<ServerSettings, ApiError> {
    signed(&ctx, &params.server)?
        .get(SETTINGS)
        .await
        .map_err(failure)
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
struct ChangeUpkeep {
    server: String,
    #[ts(optional, type = "number")]
    history: Option<i64>,
    #[ts(optional, type = "number")]
    audit: Option<i64>,
    #[ts(optional, type = "number")]
    session_idle: Option<i64>,
    #[ts(optional, type = "number")]
    session_max: Option<i64>,
    /// Whether to remind that no backup leaves the server.
    remind: Option<bool>,
    /// Changes nothing; says what the change would remove.
    dry_run: Option<bool>,
}

async fn change(ctx: Ctx, params: ChangeUpkeep) -> Result<ServerSettings, ApiError> {
    // Only what was asked for goes: the server leaves the rest as it is.
    let mut body = Map::new();
    let days = [
        ("history", params.history),
        ("audit", params.audit),
        ("sessionIdle", params.session_idle),
        ("sessionMax", params.session_max),
    ];
    for (name, days) in days {
        if let Some(days) = days {
            body.insert(name.into(), json!(days));
        }
    }
    if let Some(remind) = params.remind {
        body.insert("remind".into(), json!(remind));
    }
    body.insert("dryRun".into(), json!(params.dry_run.unwrap_or(false)));
    signed(&ctx, &params.server)?
        .patch(SETTINGS, &body)
        .await
        .map_err(failure)
}

/// Reading and packing tens of gigabytes takes this long on a slow disk.
const LONGEST_BACKUP: Duration = Duration::from_secs(60 * 60);

/// Makes a backup on the server now, and waits until it is whole.
pub(super) async fn make(remote: &Remote) -> Result<BackupFile, RemoteError> {
    let nothing = json!({});
    remote
        .post_within("/api/v1/server/backup", &nothing, LONGEST_BACKUP)
        .await
}

async fn back_up(ctx: Ctx, params: ServerId) -> Result<BackupFile, ApiError> {
    make(&signed(&ctx, &params.server)?)
        .await
        .map_err(|error| match error {
            // "Too many tries" would puzzle whoever pressed the button twice.
            RemoteError::Later(_) => ApiError::refused(
                "the server makes one backup an hour when asked, and it has made one",
            ),
            error => failure(error),
        })
}

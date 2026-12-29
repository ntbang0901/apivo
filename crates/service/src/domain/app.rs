//! App-wide matters: settings, UI state, drafts.

mod machine;

use std::collections::BTreeMap;

use apivo_local::SecretInfo;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::{
    ApiError, AppEvent, AppSettings,
    ctx::Ctx,
    diary::{frames, scrub},
    domain::workspace::usual_folder,
    network,
    route::{Nothing, Route},
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("app.info", info),
        Route::new("app.report", report),
        Route::new("app.diagnostics", diagnostics),
        Route::new("settings.get", settings),
        Route::new("settings.set", set_settings),
        Route::new("settings.change", change_settings),
        Route::new("settings.secrets", secrets),
        Route::new("settings.setSecret", set_secret),
        Route::new("state.all", states),
        Route::new("state.set", set_state),
        Route::new("draft.list", drafts),
        Route::new("draft.read", read_draft),
        Route::new("draft.save", save_draft),
        Route::new("draft.remove", remove_draft),
    ]
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: String,
    /// `macos`, `windows` or `linux`.
    platform: String,
    data_dir: String,
    /// Suggested directory for new workspaces.
    workspaces_dir: String,
    /// Where the app records its failures.
    log_file: String,
}

async fn info(ctx: Ctx, _: Nothing) -> Result<AppInfo, ApiError> {
    let home = std::env::home_dir().unwrap_or_default();
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        platform: std::env::consts::OS.into(),
        data_dir: ctx.app.data_dir().display().to_string(),
        workspaces_dir: usual_folder(&home).display().to_string(),
        log_file: ctx.app.diary().file().display().to_string(),
    })
}

/// A UI error nothing caught.
#[derive(Deserialize, TS)]
struct Mishap {
    /// The broken part, such as `tab:item`.
    place: String,
    name: String,
    message: String,
    stack: String,
}

async fn report(ctx: Ctx, params: Mishap) -> Result<(), ApiError> {
    let [place, name, message] =
        [&params.place, &params.name, &params.message].map(|text| scrub(text));
    let frames = frames(&params.stack);
    let what = format!("screen crashed at {place}: {name}: {message}\n{frames}");
    ctx.app.diary().note(&what);
    Ok(())
}

/// Enough for someone else to diagnose this machine, and safe to post publicly.
#[derive(Serialize, TS)]
struct Diagnostics {
    version: String,
    system: String,
    /// Linux only.
    desktop: Option<String>,
    log: String,
}

async fn diagnostics(ctx: Ctx, _: Nothing) -> Result<Diagnostics, ApiError> {
    Ok(Diagnostics {
        version: env!("CARGO_PKG_VERSION").into(),
        system: machine::system(),
        desktop: machine::desktop(),
        log: ctx.app.diary().to_share(),
    })
}

async fn settings(ctx: Ctx, _: Nothing) -> Result<AppSettings, ApiError> {
    Ok(AppSettings::clone(&ctx.app.settings()))
}

#[derive(Deserialize, TS)]
struct SetSettings {
    settings: AppSettings,
}

async fn set_settings(ctx: Ctx, params: SetSettings) -> Result<(), ApiError> {
    ctx.app.set_settings(params.settings)
}

#[derive(Deserialize, TS)]
struct SettingsChange {
    /// Only what the user just changed, so changes from another window are not overwritten.
    #[ts(type = "Partial<AppSettings>")]
    change: serde_json::Map<String, Value>,
}

async fn change_settings(ctx: Ctx, params: SettingsChange) -> Result<(), ApiError> {
    ctx.app.change_settings(params.change)
}

/// Names of saved passwords: `proxy`, or a certificate ID.
async fn secrets(ctx: Ctx, _: Nothing) -> Result<Vec<String>, ApiError> {
    let saved = ctx.db().secrets(network::SECRETS)?;
    Ok(saved.into_iter().map(|row| row.name).collect())
}

#[derive(Deserialize, TS)]
struct SetSecret {
    name: String,
    /// `null` deletes.
    value: Option<String>,
}

async fn set_secret(ctx: Ctx, params: SetSecret) -> Result<(), ApiError> {
    let owner = network::SECRETS;
    match params.value {
        Some(value) => {
            let info = SecretInfo::default();
            ctx.db()
                .put_secret(ctx.app.key()?, owner, &params.name, &value, &info)?;
        }
        None => ctx.db().remove_secret(owner, &params.name)?,
    }
    // So the next send uses the new password.
    ctx.app
        .set_settings(AppSettings::clone(&ctx.app.settings()))
}

#[derive(Serialize, TS)]
struct States {
    app: BTreeMap<String, Value>,
    /// Empty when no workspace is open.
    workspace: BTreeMap<String, Value>,
}

async fn states(ctx: Ctx, _: Nothing) -> Result<States, ApiError> {
    Ok(States {
        app: ctx.db().states("")?,
        workspace: match &ctx.space {
            Some(space) => ctx.db().states(&space.id)?,
            None => BTreeMap::new(),
        },
    })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SetState {
    key: String,
    /// Omitting it deletes.
    value: Option<Value>,
    /// App-wide state instead of the open workspace's.
    #[serde(default)]
    app: Option<bool>,
}

async fn set_state(ctx: Ctx, params: SetState) -> Result<(), ApiError> {
    let place = match params.app {
        Some(true) => "",
        _ => &ctx.space()?.id,
    };
    Ok(ctx
        .db()
        .set_state(place, &params.key, params.value.as_ref())?)
}

async fn drafts(ctx: Ctx, _: Nothing) -> Result<BTreeMap<String, Value>, ApiError> {
    Ok(ctx.db().drafts(&ctx.space()?.id)?)
}

#[derive(Deserialize, TS)]
struct DraftId {
    id: String,
}

/// `null` when there is no draft.
async fn read_draft(ctx: Ctx, params: DraftId) -> Result<Option<Value>, ApiError> {
    Ok(ctx.db().drafts(&ctx.space()?.id)?.remove(&params.id))
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SaveDraft {
    id: String,
    draft: Value,
    window: Option<String>,
}

async fn save_draft(ctx: Ctx, params: SaveDraft) -> Result<(), ApiError> {
    ctx.db()
        .save_draft(&ctx.space()?.id, &params.id, &params.draft)?;
    ctx.emit(AppEvent::DraftChanged {
        id: params.id,
        window: params.window,
    });
    Ok(())
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct RemoveDraft {
    id: String,
    window: Option<String>,
}

async fn remove_draft(ctx: Ctx, params: RemoveDraft) -> Result<(), ApiError> {
    ctx.db().remove_draft(&ctx.space()?.id, &params.id)?;
    ctx.emit(AppEvent::DraftChanged {
        id: params.id,
        window: params.window,
    });
    Ok(())
}

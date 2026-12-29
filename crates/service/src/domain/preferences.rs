//! Default settings, and moving settings to another machine.

use std::{fs, path::PathBuf};

use apivo_core::{APP_NAME, OLD_NAME};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use ts_rs::TS;

use crate::{
    ApiError, AppSettings,
    ctx::Ctx,
    route::{Nothing, Route},
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("settings.defaults", defaults),
        Route::new("settings.export", export),
        Route::new("settings.read", read),
    ]
}

/// Marker identifying the app's settings file.
const KIND: &str = "settings";

async fn defaults(_: Ctx, _: Nothing) -> Result<AppSettings, ApiError> {
    Ok(AppSettings::default())
}

#[derive(Deserialize, TS)]
struct SettingsPath {
    path: PathBuf,
}

/// Proxy and certificate passwords live in the encrypted store, not in settings.
async fn export(ctx: Ctx, params: SettingsPath) -> Result<(), ApiError> {
    let mut settings = AppSettings::clone(&ctx.app.settings());
    // Some people paste `user:password@` into the host field.
    if let Some((_, host)) = settings.proxy.host.rsplit_once('@') {
        settings.proxy.host = host.to_owned();
    }
    let whole = json!({ "apivo": KIND, "version": 1, "settings": settings });
    let text = serde_json::to_string_pretty(&whole)? + "\n";
    tokio::task::spawn_blocking(move || fs::write(&params.path, text).map_err(at(params.path)))
        .await?
}

#[derive(Serialize, TS)]
struct ReadSettings {
    /// Current settings, with the entries in the file replaced. Nothing is saved yet.
    settings: AppSettings,
    /// Entries in the file this app version does not understand.
    skipped: Vec<String>,
}

async fn read(ctx: Ctx, params: SettingsPath) -> Result<ReadSettings, ApiError> {
    let text = tokio::task::spawn_blocking(move || {
        fs::read_to_string(&params.path).map_err(at(params.path))
    })
    .await??;
    let whole: Value = serde_json::from_str(&text)
        .map_err(|_| ApiError::refused("this file is not JSON or is corrupted"))?;
    // Files saved under the earlier name of the app are marked with it.
    let marked = whole.get(APP_NAME).or_else(|| whole.get(OLD_NAME));
    let (Some(KIND), Some(Value::Object(given))) =
        (marked.and_then(Value::as_str), whole.get("settings"))
    else {
        return Err(ApiError::refused(format!(
            "this is not an {APP_NAME} settings file. Choose a file saved with the Export settings button"
        )));
    };
    let Value::Object(mut now) = serde_json::to_value(ctx.app.settings().as_ref())? else {
        return Err(ApiError::internal("the settings are not an object"));
    };
    let mut skipped = vec![];
    for (key, value) in given {
        if !take(&mut now, key, value) {
            skipped.push(key.clone());
        }
    }
    let mut settings: AppSettings = serde_json::from_value(Value::Object(now))?;
    settings.intro = ctx.app.settings().intro;
    Ok(ReadSettings {
        settings: settings.complete(),
        skipped,
    })
}

/// Try one entry at a time, so one unknown entry does not break the whole file.
fn take(now: &mut Map<String, Value>, key: &str, value: &Value) -> bool {
    let Some(old) = now.get(key).cloned() else {
        return false;
    };
    now.insert(key.to_owned(), value.clone());
    let fits = serde_json::from_value::<AppSettings>(Value::Object(now.clone())).is_ok();
    if !fits {
        now.insert(key.to_owned(), old);
    }
    fits
}

fn at(path: PathBuf) -> impl FnOnce(std::io::Error) -> ApiError {
    move |error| ApiError::refused(format!("{}: {error}", path.display()))
}

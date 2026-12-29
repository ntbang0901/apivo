//! Turns background runs on, off and repoints them.

use std::time::{Duration, Instant};

use apivo_core::{APP_NAME, COMMAND};
use apivo_local::now;
use serde_json::Value;

use super::{
    BackgroundStatus, Call, Kind, cron, kind, last_call, launchd, read, remove, system,
    systemd::{self, UNIT},
};
use crate::{ApiError, App};

pub(super) fn install(app: &App) -> Result<BackgroundStatus, ApiError> {
    let refused = |why: &str| ApiError::refused(why.to_owned());
    let (system, confirm) = system(app).ok_or_else(|| refused("cannot find the home directory"))?;
    let program = app.program().ok_or_else(|| {
        ApiError::refused(format!(
            "this build does not include the {COMMAND} command, so it cannot run in the background"
        ))
    })?;
    if program.to_string_lossy().contains("/AppTranslocation/") {
        return Err(refused(
            "the app is running from a temporary macOS location. Drag it into Applications and turn this on again",
        ));
    }
    let call = Call {
        program,
        data: app.data_dir(),
    };
    let kind = kind(&system);
    let started = now();
    match kind {
        Kind::Launchd => launchd::install(&system, &call),
        Kind::Systemd => cron::uninstall(&system).and_then(|()| systemd::install(&system, &call)),
        Kind::Cron => cron::install(&system, &call),
        Kind::None => {
            Err("background runs are not supported on this operating system yet".to_owned())
        }
    }
    .map_err(ApiError::refused)?;
    let mut status = read(app);
    // Cron only calls at the next minute so cannot be waited for, and an earlier recorded call is
    // not its own.
    if matches!(kind, Kind::Cron) {
        status.running = last_call(app).is_some_and(|at| at >= started);
        return Ok(status);
    }
    let Some(wait) = confirm else {
        return Ok(status);
    };
    let waiting = Instant::now();
    while last_call(app).is_none_or(|at| at < started) {
        if waiting.elapsed() >= wait {
            status.running = false;
            status.note = Some(match kind {
                Kind::Launchd => format!(
                    "macOS does not allow it to run in the background yet. Open System Settings, Login Items, and enable {APP_NAME}"
                ),
                _ => format!(
                    "the operating system cannot start the app yet. See `systemctl --user status {UNIT}`"
                ),
            });
            return Ok(status);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    status.running = true;
    Ok(status)
}

pub(super) fn uninstall(app: &App) -> Result<BackgroundStatus, ApiError> {
    if let Some((system, _)) = system(app) {
        remove(&system, kind(&system), app.data_dir()).map_err(ApiError::refused)?;
    }
    let mark = serde_json::json!({ "at": now() });
    app.db().set_state("", TURNED_OFF, Some(&mark))?;
    Ok(read(app))
}

/// When the user last turned background runs off, so a still living background process stops.
const TURNED_OFF: &str = "monitorBackgroundOff";

pub(crate) fn turned_off_since(app: &App, since: i64) -> Result<bool, ApiError> {
    let mark = app.db().state("", TURNED_OFF)?;
    let at = mark.and_then(|mark| mark.get("at").and_then(Value::as_i64));
    Ok(at.is_some_and(|at| at >= since))
}

/// The app moved, for example updated into another directory, so repoint.
pub(crate) fn repoint(app: &App) {
    let Some((system, _)) = system(app) else {
        return;
    };
    let Some(program) = app.program() else {
        return;
    };
    let call = Call {
        program,
        data: app.data_dir(),
    };
    let stale = match kind(&system) {
        Kind::Launchd => launchd::is_stale(&system, &call),
        Kind::Systemd | Kind::Cron => {
            systemd::is_stale(&system, &call) || cron::is_stale(&system, &call)
        }
        Kind::None => false,
    };
    if stale && let Err(error) = install(app) {
        app.diary().note(&format!(
            "background run: {}",
            crate::diary::scrub(&error.message)
        ));
    }
}

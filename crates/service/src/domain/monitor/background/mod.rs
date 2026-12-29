//! Runs monitors with the app closed: the operating system calls `apivo monitor tick` every
//! minute.
//!
//! One switch per machine. Tests do not call the real `launchctl`, `systemctl` or `crontab`: they
//! give a directory standing in for home, and the commands are recorded there.

mod cron;
mod launchd;
mod switch;
mod system;
mod systemd;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use apivo_local::{home, now};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::{ApiError, App, ctx::Ctx, route::Nothing};
use switch::{install, uninstall};
pub(super) use switch::{repoint, turned_off_since};
use system::System;

/// Directory standing in for home in tests.
pub(crate) const ENV: &str = "APIVO_BACKGROUND";
/// Called every minute, so older than this means the system stopped calling.
const STALE: i64 = 150_000;

#[derive(Clone, Debug)]
pub(crate) struct Fake {
    pub dir: PathBuf,
    /// Wait for proof of a real call before reporting it on.
    pub confirm: Option<Duration>,
}

impl Fake {
    pub fn from_env() -> Option<Self> {
        let dir = std::env::var_os(ENV).filter(|dir| !dir.is_empty())?;
        Some(Self {
            dir: dir.into(),
            confirm: None,
        })
    }
}

#[derive(Clone, Debug, Default, Serialize, TS)]
pub(super) struct BackgroundStatus {
    /// This operating system and build can run in the background.
    supported: bool,
    on: bool,
    /// The system really called in the last few minutes.
    running: bool,
    /// Installed files.
    file: Option<String>,
    /// What the user needs to know or still do.
    note: Option<String>,
}

/// The folders a schedule made under the earlier name of the app may name for this data.
fn earlier_data(data: &Path) -> Vec<PathBuf> {
    let own = Some(data.to_owned());
    own.into_iter().chain(home::earlier_of(data)).collect()
}

/// What a scheduler needs to call the app.
struct Call<'a> {
    program: &'a Path,
    data: &'a Path,
}

#[derive(Clone, Copy)]
enum Kind {
    Launchd,
    Systemd,
    Cron,
    None,
}

fn kind(system: &System) -> Kind {
    if cfg!(target_os = "macos") {
        Kind::Launchd
    } else if !cfg!(unix) {
        Kind::None
    } else if system.record
        || system
            .run("systemctl", &["--user", "show-environment"])
            .is_ok()
    {
        Kind::Systemd
    } else {
        Kind::Cron
    }
}

fn system(app: &App) -> Option<(System, Option<Duration>)> {
    match app.fake_background() {
        Some(fake) => {
            let system = System {
                home: fake.dir.clone(),
                record: true,
            };
            Some((system, fake.confirm))
        }
        None => {
            let system = System {
                home: std::env::home_dir()?,
                record: false,
            };
            Some((system, Some(Duration::from_secs(10))))
        }
    }
}

/// Installed files. On Linux check both ways, since the one chosen depends on the session.
fn installed(system: &System, kind: Kind, data: &Path) -> Option<String> {
    let timer = || {
        let earlier = || systemd::earlier_timer(system, data);
        file_at(systemd::timer(system)).or_else(|| file_at(earlier()?))
    };
    let line = || cron::installed(system).then(|| "crontab".to_owned());
    match kind {
        Kind::Launchd => {
            file_at(launchd::path(system)).or_else(|| file_at(launchd::earlier_path(system, data)?))
        }
        Kind::Systemd => timer().or_else(line),
        Kind::Cron => line().or_else(timer),
        Kind::None => None,
    }
}

fn remove(system: &System, kind: Kind, data: &Path) -> Result<(), String> {
    match kind {
        Kind::Launchd => launchd::uninstall(system, data),
        Kind::Systemd | Kind::Cron => {
            cron::uninstall(system)?;
            systemd::uninstall(system, data)
        }
        Kind::None => Ok(()),
    }
}

fn file_at(path: PathBuf) -> Option<String> {
    path.is_file().then(|| path.display().to_string())
}

fn last_call(app: &App) -> Option<i64> {
    let mark = app.db().state("", "monitorTick").ok().flatten()?;
    mark.get("at").and_then(Value::as_i64)
}

fn read(app: &App) -> BackgroundStatus {
    let Some((system, _)) = system(app) else {
        return BackgroundStatus::default();
    };
    let kind = kind(&system);
    if matches!(kind, Kind::None) || app.program().is_none() {
        return BackgroundStatus::default();
    }
    let file = installed(&system, kind, app.data_dir());
    let on = file.is_some();
    // Only timers stop when the user logs out; crontab does not.
    let is_timer = file.as_deref().is_some_and(|file| file.ends_with(".timer"));
    BackgroundStatus {
        supported: true,
        on,
        running: on && last_call(app).is_some_and(|at| now() - at < STALE),
        file,
        note: is_timer.then(|| systemd::LINGER.to_owned()),
    }
}

async fn blocking(
    ctx: Ctx,
    work: impl FnOnce(&App) -> Result<BackgroundStatus, ApiError> + Send + 'static,
) -> Result<BackgroundStatus, ApiError> {
    tokio::task::spawn_blocking(move || work(&ctx.app)).await?
}

pub(super) async fn status(ctx: Ctx, _: Nothing) -> Result<BackgroundStatus, ApiError> {
    blocking(ctx, |app| Ok(read(app))).await
}

pub(super) async fn on(ctx: Ctx, _: Nothing) -> Result<BackgroundStatus, ApiError> {
    blocking(ctx, install).await
}

pub(super) async fn off(ctx: Ctx, _: Nothing) -> Result<BackgroundStatus, ApiError> {
    blocking(ctx, uninstall).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Turning on from a session that cannot talk to systemd gives crontab. Other sessions must see
    /// it and turn it off, or the app says off while monitors still run.
    #[test]
    fn a_schedule_made_the_other_way_is_still_seen_and_removed() {
        let home = tempfile::tempdir().unwrap();
        let system = System {
            home: home.path().to_owned(),
            record: true,
        };
        let call = Call {
            program: Path::new("/opt/apivo"),
            data: Path::new("/du-lieu"),
        };
        cron::install(&system, &call).unwrap();
        assert_eq!(
            installed(&system, Kind::Systemd, call.data).as_deref(),
            Some("crontab")
        );
        remove(&system, Kind::Systemd, call.data).unwrap();
        assert_eq!(installed(&system, Kind::Systemd, call.data), None);

        systemd::install(&system, &call).unwrap();
        assert!(installed(&system, Kind::Cron, call.data).is_some());
        remove(&system, Kind::Cron, call.data).unwrap();
        assert_eq!(installed(&system, Kind::Cron, call.data), None);
    }
}

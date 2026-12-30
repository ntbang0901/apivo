use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, PoisonError},
    time::{Duration, Instant},
};

use apivo_core::env_var;
use apivo_local::{FileKey, home};
use apivo_service::{ApiError, App, AppEvent, Envelope, Events, Options, Shell, usual_bin_dirs};
use tauri::{AppHandle, Emitter, Manager};

use crate::windows::Windows;

/// How long the earlier version may take to quit after it started this one.
const HANDOVER: Duration = Duration::from_secs(10);

/// The core, opened on the first call. If opening fails that call reports why to the UI, and the next
/// call tries again.
#[derive(Default)]
pub struct Engine(Mutex<Option<App>>);

impl Engine {
    pub fn open(&self, handle: &AppHandle) -> Result<App, ApiError> {
        let mut opened = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(app) = &*opened {
            return Ok(app.clone());
        }
        let (data_dir, moved) = ready_data_dir(handle)?;
        let app = App::start(Options {
            key: Arc::new(FileKey(data_dir.join("key"))),
            data_dir,
            shell: Shell::Login,
            program: program(),
            bin_dirs: usual_bin_dirs(),
        })?;
        if moved {
            app.diary()
                .note("data copied from the folder of the earlier app name");
        }
        tauri::async_runtime::spawn(forward(app.events(), handle.clone()));
        // The monitor clock needs a runtime, and the first call can come from a plain thread.
        let clock = app.clone();
        tauri::async_runtime::spawn(async move { clock.keep_time() });
        let copies = app.clone();
        tauri::async_runtime::spawn(async move { copies.keep_backup_copies() });
        let door = app.clone();
        tauri::async_runtime::spawn(async move { door.listen_for_agents() });
        *opened = Some(app.clone());
        Ok(app)
    }

    pub fn opened(&self) -> Option<App> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// This same program is also the `apivo` command, except on Windows, where the app cannot print to the
/// command line.
fn program() -> Option<PathBuf> {
    apivo_cli::own_program().filter(|_| !cfg!(windows))
}

/// The folder named to run the app on other data, for example while testing.
fn asked() -> Option<PathBuf> {
    env_var("DATA").map(PathBuf::from)
}

fn base(handle: &AppHandle) -> Result<PathBuf, ApiError> {
    let own = handle.path().app_data_dir().map_err(ApiError::internal)?;
    let base = own.parent().map(Path::to_owned);
    base.ok_or_else(|| ApiError::internal("the app data folder has no parent"))
}

/// Where the data is or will be, without bringing anything over. For the log, which must not wait.
pub fn data_dir(handle: &AppHandle) -> Result<PathBuf, ApiError> {
    if let Some(dir) = asked() {
        return Ok(dir);
    }
    // A development build must not touch real data.
    Ok(home::usual(&base(handle)?, cfg!(debug_assertions)))
}

/// The data folder, holding what the app kept under its earlier name. Also says whether that was
/// copied over just now.
fn ready_data_dir(handle: &AppHandle) -> Result<(PathBuf, bool), ApiError> {
    let base = base(handle)?;
    let dev = cfg!(debug_assertions);
    let done = home::database_in(&home::usual(&base, dev)).exists();
    // The window asks for several things at once, each opening again after one failed: they share the wait.
    static FIRST: OnceLock<Instant> = OnceLock::new();
    let patience = HANDOVER.saturating_sub(FIRST.get_or_init(Instant::now).elapsed());
    let dir = home::data_dir(Some(&base), asked().as_deref(), dev, patience)
        .map_err(|error| ApiError::refused(error.to_string()))?;
    let moved = !done
        && dir == home::usual(&base, dev)
        && home::database_in(&home::earlier(&base, dev)).exists();
    Ok((dir, moved))
}

/// Before the window is made, which reads where it was last.
pub fn bring_window_state() {
    if let Some(base) = home::config_base_dir()
        && asked().is_none()
    {
        home::bring_window_state(&base);
    }
}

async fn forward(mut events: Events, handle: AppHandle) {
    while let Some(envelope) = events.next().await {
        if let Envelope {
            workspace: Some(id),
            event: AppEvent::WorkspaceRemoved,
        } = &envelope
        {
            handle.state::<Windows>().forget(id);
        }
        // Only fails when the window is closing.
        let _ = handle.emit("engine", envelope);
    }
}

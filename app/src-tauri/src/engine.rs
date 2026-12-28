use std::{
    env,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use s1post_local::FileKey;
use s1post_service::{ApiError, App, AppEvent, Envelope, Events, Options, Shell, usual_bin_dirs};
use tauri::{AppHandle, Emitter, Manager};

use crate::windows::Windows;

/// Runs the app on another data folder, for example while testing.
const DATA: &str = "S1POST_DATA";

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
        let data_dir = data_dir(handle)?;
        let app = App::start(Options {
            key: Arc::new(FileKey(data_dir.join("key"))),
            data_dir,
            shell: Shell::Login,
            program: program(),
            bin_dirs: usual_bin_dirs(),
        })?;
        tauri::async_runtime::spawn(forward(app.events(), handle.clone()));
        // The monitor clock needs a runtime, and the first call can come from a plain thread.
        let clock = app.clone();
        tauri::async_runtime::spawn(async move { clock.keep_time() });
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

/// This same program is also the `s1post` command, except on Windows, where the app cannot print to the
/// command line.
fn program() -> Option<PathBuf> {
    env::current_exe().ok().filter(|_| !cfg!(windows))
}

pub fn data_dir(handle: &AppHandle) -> Result<PathBuf, ApiError> {
    if let Some(dir) = env::var_os(DATA) {
        return Ok(dir.into());
    }
    let dir = handle.path().app_data_dir().map_err(ApiError::internal)?;
    // A development build must not touch real data.
    Ok(if cfg!(debug_assertions) {
        dir.join("dev")
    } else {
        dir
    })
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

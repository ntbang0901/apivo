use std::{
    env,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use s1post_local::FileKey;
use s1post_service::{ApiError, App, AppEvent, Envelope, Events, Options, Shell, usual_bin_dirs};
use tauri::{AppHandle, Emitter, Manager};

use crate::windows::Windows;

/// Chạy app trên một thư mục dữ liệu khác, ví dụ khi thử.
const DATA: &str = "S1POST_DATA";

/// Phần ruột, được mở ở lời gọi đầu tiên. Mở hỏng thì lời gọi đó báo lý do ra giao diện, và lần gọi
/// sau thử mở lại.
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
        // Đồng hồ của monitor cần runtime, mà lời gọi đầu tiên có thể tới từ luồng thường.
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

/// Chính chương trình này cũng là lệnh `s1post`, trừ trên Windows: ở đó app không in được gì ra dòng
/// lệnh.
fn program() -> Option<PathBuf> {
    env::current_exe().ok().filter(|_| !cfg!(windows))
}

pub fn data_dir(handle: &AppHandle) -> Result<PathBuf, ApiError> {
    if let Some(dir) = env::var_os(DATA) {
        return Ok(dir.into());
    }
    let dir = handle.path().app_data_dir().map_err(ApiError::internal)?;
    // Bản đang phát triển không được đụng vào dữ liệu thật.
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
        // Chỉ hỏng khi cửa sổ đang đóng.
        let _ = handle.emit("engine", envelope);
    }
}

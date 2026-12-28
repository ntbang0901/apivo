//! Operations on the window itself: open another, bring to front, close.

use std::time::Duration;

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use s1post_service::ApiError;
use serde_json::json;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window};

use crate::{engine::Engine, menu, windows::Windows};

/// A new window is offset this far from the current one, so they do not sit exactly on top of each other.
const STEP: f64 = 28.0;

/// Longer than the time the UI gives itself to save before closing.
const LAST_WORDS: Duration = Duration::from_secs(5);

// Must be `async`: creating a window in a plain command freezes Windows.
#[tauri::command]
pub async fn open_window(handle: AppHandle, path: String) -> Result<(), ApiError> {
    open(&handle, &path).map_err(ApiError::internal)
}

/// Opens another window on this folder.
pub fn open(handle: &AppHandle, folder: &str) -> tauri::Result<()> {
    let windows = handle.state::<Windows>();
    let mut config = handle.config().app.windows[0].clone();
    let beside = windows
        .front()
        .and_then(|label| handle.get_webview_window(&label));
    if let Some(beside) = beside
        && !beside.is_fullscreen()?
    {
        let scale = beside.scale_factor()?;
        let size = beside.inner_size()?.to_logical(scale);
        let place = beside.outer_position()?.to_logical::<f64>(scale);
        (config.width, config.height) = (size.width, size.height);
        config.x = Some(place.x + STEP);
        config.y = Some(place.y + STEP);
    }
    let folder = utf8_percent_encode(folder, NON_ALPHANUMERIC);
    config.url = WebviewUrl::App(format!("index.html#workspace={folder}").into());
    config.label = windows.add();
    let built =
        WebviewWindowBuilder::from_config(handle, &config).and_then(WebviewWindowBuilder::build);
    if built.is_err() {
        windows.remove(&config.label);
    }
    built.map(drop)
}

/// Shows the window for the first time, once the page has something to show. Sooner means a blank frame.
pub fn show_first(window: &Window, windows: &Windows) {
    if windows.show_once(window.label()) && !cfg!(feature = "selftest") {
        // If it cannot be shown, there is nowhere left to report that.
        let _ = window.show();
    }
}

/// Brings this window to the front.
pub fn show(handle: &AppHandle, label: &str) {
    handle.state::<Windows>().bring_forward(label);
    let is_shown = handle.state::<Windows>().is_shown(label);
    if let Some(window) = handle.get_webview_window(label)
        && is_shown
        && !cfg!(feature = "selftest")
    {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Closes windows one by one so each page saves what was just typed. Closing the last one quits the app.
pub fn quit(handle: &AppHandle) {
    for window in handle.webview_windows().into_values() {
        let _ = window.close();
    }
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        // A hung page never answers, and an app that cannot quit is worse than losing the last few characters.
        tokio::time::sleep(LAST_WORDS).await;
        handle.exit(0);
    });
}

/// The user clicked close. The page saves and closes itself, but a dead or hung page never does,
/// so after too long the window is closed for it.
pub fn insist_on_closing(window: &Window) {
    let handle = window.app_handle().clone();
    let label = window.label().to_owned();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(LAST_WORDS).await;
        if let Some(window) = handle.get_webview_window(&label) {
            crate::note(
                &handle,
                &format!("window {label} did not close on its own and was closed by force"),
            );
            let _ = window.destroy();
        }
    });
}

/// The window is gone for good.
pub fn closed(handle: &AppHandle, label: &str) {
    release(handle, handle.state::<Windows>().remove(label));
    handle.state::<menu::MenuBar>().drop_window(label);
    menu::refresh(handle);
}

/// Releases the workspaces a page has stopped using.
pub fn release(handle: &AppHandle, workspaces: impl IntoIterator<Item = String>) {
    let Some(app) = handle.state::<Engine>().opened() else {
        return;
    };
    for id in workspaces {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = app.call(Some(&id), "workspace.close", json!({})).await;
        });
    }
}

/// Links and folders waiting for this page to open them.
#[tauri::command]
pub fn take_arrivals(window: Window, windows: State<'_, Windows>) -> Vec<String> {
    windows.take(window.label())
}

/// Turns the WebKit web inspector on or off.
#[tauri::command]
pub fn inspect(window: WebviewWindow) {
    if window.is_devtools_open() {
        window.close_devtools();
    } else {
        window.open_devtools();
    }
}

#[tauri::command]
pub fn set_menu_bar(window: Window, bar: State<'_, menu::MenuBar>, menus: Vec<menu::Menu>) {
    bar.set(window.label(), menus);
    menu::refresh(window.app_handle());
}

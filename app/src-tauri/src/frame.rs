//! Việc làm với chính cửa sổ: mở thêm, đưa ra trước, đóng.

use std::time::Duration;

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use s1post_service::ApiError;
use serde_json::json;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window};

use crate::{engine::Engine, menu, windows::Windows};

/// Cửa sổ mới lệch chừng này so với cửa sổ đang dùng, để không nằm đè khít lên nhau.
const STEP: f64 = 28.0;

/// Dài hơn quãng mà giao diện tự cho mình để ghi nốt trước khi đóng.
const LAST_WORDS: Duration = Duration::from_secs(5);

// Phải là `async`: tạo cửa sổ trong một lệnh thường thì Windows đứng luôn.
#[tauri::command]
pub async fn open_window(handle: AppHandle, path: String) -> Result<(), ApiError> {
    open(&handle, &path).map_err(ApiError::internal)
}

/// Mở thêm một cửa sổ với thư mục này.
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

/// Hiện cửa sổ lần đầu, khi trang đã có gì để xem. Hiện sớm hơn thì người dùng thấy một khung trắng.
pub fn show_first(window: &Window, windows: &Windows) {
    if windows.show_once(window.label()) && !cfg!(feature = "selftest") {
        // Không hiện được thì cũng không còn chỗ nào để báo.
        let _ = window.show();
    }
}

/// Đưa cửa sổ này ra trước mặt.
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

/// Đóng từng cửa sổ, để mỗi trang ghi nốt những gì vừa gõ. Cửa sổ cuối cùng đóng thì app tắt.
pub fn quit(handle: &AppHandle) {
    for window in handle.webview_windows().into_values() {
        let _ = window.close();
    }
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        // Trang bị treo thì không bao giờ trả lời, mà không tắt được app còn tệ hơn mất vài chữ cuối.
        tokio::time::sleep(LAST_WORDS).await;
        handle.exit(0);
    });
}

/// Người dùng bấm đóng. Trang được ghi nốt rồi tự đóng, nhưng trang đã chết hay bị treo thì không bao
/// giờ làm việc đó, nên quá lâu thì đóng thay nó.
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

/// Cửa sổ đã đóng hẳn.
pub fn closed(handle: &AppHandle, label: &str) {
    release(handle, handle.state::<Windows>().remove(label));
    handle.state::<menu::MenuBar>().drop_window(label);
    menu::refresh(handle);
}

/// Trả lại những workspace mà một trang đã thôi dùng.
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

/// Link và thư mục đang chờ trang này mở.
#[tauri::command]
pub fn take_arrivals(window: Window, windows: State<'_, Windows>) -> Vec<String> {
    windows.take(window.label())
}

/// Bật hoặc tắt công cụ kiểm tra trang của WebKit.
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

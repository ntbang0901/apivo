//! Cửa sổ của s1post. Mọi việc của app nằm trong `s1post-service`; ở đây chỉ nối nó với webview.

// Trên Windows, bản phát hành không được kéo theo một cửa sổ dòng lệnh.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod blob;
mod engine;
#[cfg(feature = "selftest")]
mod selftest;

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use engine::Engine;
use s1post_service::ApiError;
use serde_json::Value;
use tauri::{
    AppHandle, Emitter, Manager, State, Url, Window, Wry, plugin::TauriPlugin,
    webview::PageLoadEvent,
};

/// Quá lâu mà giao diện chưa báo đã vẽ xong thì vẫn hiện cửa sổ, để người dùng còn thấy có gì hỏng.
const PATIENCE: Duration = Duration::from_secs(3);

/// Cửa sổ đã hiện ra lần đầu chưa.
#[derive(Default)]
struct Shown(AtomicBool);

#[tauri::command]
async fn call(
    handle: AppHandle,
    engine: State<'_, Engine>,
    workspace: Option<String>,
    method: String,
    params: Value,
) -> Result<Value, ApiError> {
    let app = engine.open(&handle)?;
    app.call(workspace.as_deref(), &method, params).await
}

/// Màn hình đầu tiên đã vẽ xong. Hiện cửa sổ sớm hơn thì người dùng thấy một khung trắng.
#[tauri::command]
fn ready(window: Window, shown: State<'_, Shown>) {
    show_once(&window, &shown);
}

fn show_once(window: &Window, shown: &Shown) {
    if !shown.0.swap(true, Ordering::Relaxed) && !cfg!(feature = "selftest") {
        // Không hiện được thì cũng không còn chỗ nào để báo.
        let _ = window.show();
    }
}

/// Giữ cho trang của app không bị trang khác thay mất, ví dụ khi người dùng thả nhầm một đường link
/// vào cửa sổ. Khung xem trước nằm trong trang cũng đi qua đây.
fn stay_home() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::<Wry>::new("stay-home")
        .on_navigation(|webview, url| is_home(url, webview.config().build.dev_url.as_ref()))
        .build()
}

fn is_home(url: &Url, dev: Option<&Url>) -> bool {
    let schemes = ["tauri", blob::SCHEME, "about", "blob", "data"];
    let hosts = ["tauri.localhost", "s1blob.localhost"];
    schemes.contains(&url.scheme())
        || url.host_str().is_some_and(|host| hosts.contains(&host))
        || tauri::is_dev() && dev.is_some_and(|dev| dev.origin() == url.origin())
}

fn main() {
    let builder = tauri::Builder::default();
    // Plugin này phải đứng đầu: bản mở sau chỉ gọi bản đang chạy rồi tắt.
    #[cfg(not(feature = "selftest"))]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(|handle, _, _| {
            if let Some(window) = handle.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .invoke_handler(tauri::generate_handler![call, ready]);
    #[cfg(feature = "selftest")]
    let builder = builder
        .plugin(selftest::plugin())
        .invoke_handler(tauri::generate_handler![
            call,
            ready,
            selftest::press_menu,
            selftest::report
        ]);

    let app = builder
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(stay_home())
        .manage(Engine::default())
        .manage(Shown::default())
        .register_asynchronous_uri_scheme_protocol(blob::SCHEME, |context, request, responder| {
            let app = context.app_handle().state::<Engine>().opened();
            // Body có thể nặng hàng trăm MB, đừng chép nó trên luồng vẽ cửa sổ.
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(blob::answer(app, &request));
            });
        })
        .on_menu_event(|handle, event| {
            let _ = handle.emit("menu", event.id().as_ref());
        })
        .on_page_load(|webview, payload| {
            if payload.event() != PageLoadEvent::Finished {
                return;
            }
            let window = webview.window();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(PATIENCE).await;
                show_once(&window, &window.state::<Shown>());
            });
            #[cfg(feature = "selftest")]
            selftest::start(webview);
        });
    // Trang chết vì thiếu bộ nhớ thì mở lại: chữ chưa lưu nằm trong bản nháp nên không mất.
    #[cfg(target_os = "macos")]
    let app = app.on_web_content_process_terminate(|webview| {
        let _ = webview.reload();
    });

    #[allow(unused_mut, reason = "chỉ bản tự kiểm tra mới đổi")]
    let mut app = app
        .build(tauri::generate_context!())
        .expect("không mở được cửa sổ");
    #[cfg(all(feature = "selftest", target_os = "macos"))]
    app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
    app.run(|_, _| {});
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_pages_may_fill_the_window() {
        let home = |url: &str| is_home(&Url::parse(url).unwrap(), None);
        assert!(home("tauri://localhost/index.html"));
        assert!(home("http://tauri.localhost/"));
        assert!(home("s1blob://localhost/response%2F1"));
        assert!(home("about:blank"));
        assert!(!home("https://example.com/"));
        assert!(!home("http://tauri.localhost.example.com/"));
        assert!(!home("file:///Users/a/b.html"));
        assert!(!home("http://127.0.0.1:4173/"));
    }
}

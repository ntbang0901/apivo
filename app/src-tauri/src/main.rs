//! Cửa sổ của s1post. Mọi việc của app nằm trong `s1post-service`; ở đây chỉ nối nó với webview.

// Trên Windows, bản phát hành không được kéo theo một cửa sổ dòng lệnh.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod arrivals;
mod blob;
mod engine;
mod frame;
#[cfg(target_os = "linux")]
mod linux;
mod menu;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod recover;
#[cfg(feature = "selftest")]
mod selftest;
mod updates;
mod windows;

use std::{env, ffi::OsStr, path::Path, process::ExitCode, time::Duration};

use engine::Engine;
use menu::MenuBar;
use s1post_service::{ApiError, Diary};
use serde_json::Value;
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, State, Url, Window, WindowEvent, Wry,
    plugin::TauriPlugin, webview::PageLoadEvent,
};
use updates::Updates;
use windows::Windows;

/// Quá lâu mà giao diện chưa báo đã vẽ xong thì vẫn hiện cửa sổ, để người dùng còn thấy có gì hỏng.
const PATIENCE: Duration = Duration::from_secs(3);

#[tauri::command]
async fn call(
    window: Window,
    engine: State<'_, Engine>,
    windows: State<'_, Windows>,
    workspace: Option<String>,
    method: String,
    params: Value,
) -> Result<Value, ApiError> {
    let handle = window.app_handle();
    let app = engine.open(handle)?;
    let result = app.call(workspace.as_deref(), &method, params).await?;
    let orphan = windows.note(window.label(), workspace.as_deref(), &method, &result);
    frame::release(handle, orphan);
    Ok(result)
}

/// Màn hình đầu tiên của trang đã vẽ xong.
#[tauri::command]
fn ready(window: Window, windows: State<'_, Windows>) {
    frame::release(window.app_handle(), windows.settle(window.label()));
    frame::show_first(&window, &windows);
}

/// Mở lâu thì hiện cửa sổ cùng màn khởi động. Trang chưa mở xong nên chưa trả lại gì như `ready`.
#[tauri::command]
fn appear(window: Window, windows: State<'_, Windows>) {
    frame::show_first(&window, &windows);
}

/// Người dùng chọn một mục trên thanh menu.
fn on_menu(handle: &AppHandle, id: &str) {
    if id == menu::QUIT {
        return frame::quit(handle);
    }
    if let Some(front) = handle.state::<Windows>().front() {
        let _ = handle.emit_to(front, "menu", id);
    }
}

fn on_window(window: &Window, event: &WindowEvent) {
    let handle = window.app_handle();
    match event {
        WindowEvent::Focused(true) => {
            handle.state::<Windows>().bring_forward(window.label());
            menu::refresh(handle);
        }
        WindowEvent::CloseRequested { .. } => frame::insist_on_closing(window),
        WindowEvent::Destroyed => frame::closed(handle, window.label()),
        _ => {}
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

/// Mở app lần nữa khi nó đang chạy: đưa những gì được gõ kèm tới app đang chạy, hoặc chỉ hiện nó ra.
#[cfg(not(feature = "selftest"))]
fn opened_again(handle: &AppHandle, args: &[String], folder: &str) {
    let given = arrivals::from_args(args.get(1..).unwrap_or_default(), folder.as_ref());
    if given.is_empty()
        && let Some(front) = handle.state::<Windows>().front()
    {
        frame::show(handle, &front);
    }
    arrivals::receive(handle, given);
}

/// Cùng một chương trình là cả app lẫn lệnh `s1post` trong terminal, tùy nó được gọi bằng tên nào.
/// Nhờ vậy app không phải mang theo một bản nữa của phần gửi request.
fn main() -> ExitCode {
    if is_command(env::args_os().next().as_deref()) {
        return s1post_cli::main();
    }
    open_app();
    ExitCode::SUCCESS
}

fn is_command(name: Option<&OsStr>) -> bool {
    let name = name.and_then(|name| Path::new(name).file_name());
    name.is_some_and(|name| name == "s1post")
}

fn open_app() {
    let builder = tauri::Builder::default();
    // Plugin này phải đứng đầu: bản mở sau chỉ gọi bản đang chạy rồi tắt.
    #[cfg(not(feature = "selftest"))]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(
            |handle, args, folder| {
                opened_again(handle, &args, &folder);
            },
        ))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                // Cửa sổ mở thêm nằm cạnh cửa sổ đã gọi nó, không về chỗ của lần chạy trước.
                .with_filter(|label| label == windows::MAIN)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            call,
            ready,
            appear,
            frame::open_window,
            frame::take_arrivals,
            frame::set_menu_bar,
            frame::inspect,
            updates::check_update,
            updates::install_update,
            updates::restart_to_update,
        ]);
    #[cfg(feature = "selftest")]
    let builder = builder
        .plugin(selftest::plugin())
        .invoke_handler(tauri::generate_handler![
            call,
            ready,
            appear,
            frame::open_window,
            frame::take_arrivals,
            frame::set_menu_bar,
            frame::inspect,
            updates::check_update,
            updates::install_update,
            updates::restart_to_update,
            selftest::press_menu,
            selftest::arrive,
            selftest::list_windows,
            selftest::report,
        ]);

    let app = builder
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(stay_home());
    #[cfg(target_os = "linux")]
    let app = app.plugin(linux::watch_pages());
    let app = app
        .manage(Engine::default())
        .manage(Windows::default())
        .manage(MenuBar::default())
        .manage(Updates::default())
        .register_asynchronous_uri_scheme_protocol(blob::SCHEME, |context, request, responder| {
            let app = context.app_handle().state::<Engine>().opened();
            // Body có thể nặng hàng trăm MB, đừng chép nó trên luồng vẽ cửa sổ.
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(blob::answer(app, &request));
            });
        })
        .setup(|app| {
            if let Ok(dir) = engine::data_dir(app.handle()) {
                Diary::new(&dir).watch_panics();
            }
            let args: Vec<String> = env::args().skip(1).collect();
            let folder = env::current_dir().unwrap_or_default();
            arrivals::receive(app.handle(), arrivals::from_args(&args, &folder));
            Ok(())
        })
        .on_menu_event(|handle, event| on_menu(handle, event.id().as_ref()))
        .on_window_event(on_window)
        .on_page_load(|webview, payload| {
            let window = webview.window();
            if payload.event() == PageLoadEvent::Started {
                return window.state::<Windows>().reload(window.label());
            }
            #[cfg(feature = "selftest")]
            selftest::start(webview);
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(PATIENCE).await;
                frame::show_first(&window, &window.state::<Windows>());
            });
        });
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let app = app.manage(recover::Reopened::default());
    #[cfg(target_os = "macos")]
    let app = app.on_web_content_process_terminate(|webview| recover::page_died(webview, ""));

    #[allow(unused_mut, reason = "chỉ bản tự kiểm tra mới đổi")]
    let mut app = app
        .build(tauri::generate_context!())
        .expect("không mở được cửa sổ");
    #[cfg(all(feature = "selftest", target_os = "macos"))]
    app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
    app.run(|handle, event| match event {
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => arrivals::receive(handle, arrivals::from_urls(&urls)),
        // Thiếu dòng này trong nhật ký nghĩa là lần đó app bị tắt ngang.
        RunEvent::Exit => {
            note(handle, "app closed");
            updates::finish(handle);
        }
        _ => {}
    });
}

fn note(handle: &AppHandle, what: &str) {
    if let Some(app) = handle.state::<Engine>().opened() {
        app.diary().note(what);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_name_it_is_called_by_makes_it_a_command() {
        let called = |name: &str| is_command(Some(OsStr::new(name)));
        assert!(called("s1post"));
        assert!(called("/Users/a/.local/bin/s1post"));
        assert!(!called(
            "/Applications/s1post.app/Contents/MacOS/s1post-app"
        ));
        assert!(!is_command(None));
    }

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

//! The s1post window. The app's work lives in `s1post-service`; this only connects it to the webview.

// On Windows, a release build must not bring up a console window.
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

/// Show the window anyway if the UI takes this long to report it has drawn, so the failure is visible.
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

/// The page has drawn its first screen.
#[tauri::command]
fn ready(window: Window, windows: State<'_, Windows>) {
    frame::release(window.app_handle(), windows.settle(window.label()));
    frame::show_first(&window, &windows);
}

/// A slow start shows the window with its splash screen. The page is still loading, unlike in `ready`.
#[tauri::command]
fn appear(window: Window, windows: State<'_, Windows>) {
    frame::show_first(&window, &windows);
}

/// The user picked an item on the menu bar.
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

/// Keeps the app's page from being replaced by another one, for example when a link is dropped on the
/// window by mistake. The preview frame inside the page goes through here too.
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

/// Opening the app while it is running: hand what was typed to the running app, or just show it.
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

/// The same program is both the app and the `s1post` command in a terminal, depending on the name it
/// was called by, so the app does not have to ship a second copy of the request engine.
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
    // This plugin must come first: a second instance only calls the running one and exits.
    #[cfg(not(feature = "selftest"))]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(
            |handle, args, folder| {
                opened_again(handle, &args, &folder);
            },
        ))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                // An extra window sits next to the one that opened it, not where the last run left one.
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
            // A body can be hundreds of MB, do not copy it on the window thread.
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

    #[allow(unused_mut, reason = "only the selftest build changes it")]
    let mut app = app
        .build(tauri::generate_context!())
        .expect("could not open the window");
    #[cfg(all(feature = "selftest", target_os = "macos"))]
    app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
    app.run(|handle, event| match event {
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => arrivals::receive(handle, arrivals::from_urls(&urls)),
        // If this line is missing from the log, the app was killed that time.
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

//! Where WebKitGTK needs extra help.

use tauri::{Wry, plugin::TauriPlugin};
use webkit2gtk::WebViewExt;

use crate::recover;

/// Tauri only reports a dead page on macOS.
pub fn watch_pages() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::<Wry>::new("watch-pages")
        .on_webview_ready(|webview| {
            let own = webview.clone();
            let _ = webview.with_webview(move |platform| {
                platform
                    .inner()
                    .connect_web_process_terminated(move |_, why| {
                        recover::page_died(&own, &format!(" ({why:?})"));
                    });
            });
        })
        .build()
}

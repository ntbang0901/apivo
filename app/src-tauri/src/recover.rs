//! A window's page dies midway, from lack of memory or a fault in the embedded browser. Left alone,
//! the user is stuck with a blank frame.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use s1post_service::Language;
use tauri::{Manager, Webview};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::{engine::Engine, note};

/// Dying again this soon after a reload means another reload will not help, so ask the user.
const TOO_SOON: Duration = Duration::from_secs(10);

/// When each window's page was last reloaded.
#[derive(Default)]
pub struct Reopened(Mutex<HashMap<String, Instant>>);

impl Reopened {
    /// Whether to reload automatically this time.
    fn again(&self, label: &str, now: Instant) -> bool {
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match last.insert(label.to_owned(), now) {
            Some(before) => now.duration_since(before) > TOO_SOON,
            None => true,
        }
    }
}

/// Reloads the page. Unsaved text is in the draft, so it is not lost.
pub fn page_died(webview: &Webview, why: &str) {
    let handle = webview.app_handle();
    let label = webview.label();
    let reopens = handle.state::<Reopened>().again(label, Instant::now());
    let then = if reopens {
        "opening it again"
    } else {
        "asking what to do"
    };
    note(
        handle,
        &format!("the page of window {label} died{why}, {then}"),
    );
    if reopens || cfg!(feature = "selftest") {
        let _ = webview.reload();
    } else {
        ask(webview);
    }
}

fn ask(webview: &Webview) {
    let handle = webview.app_handle();
    let opened = handle.state::<Engine>().opened();
    let is_vietnamese = opened.is_some_and(|app| app.language() == Language::Vi);
    let [title, message, reload, close] = if is_vietnamese {
        [
            "Cửa sổ này vừa gặp lỗi",
            "Trang bên trong đã dừng hai lần liền. Chữ chưa lưu vẫn còn, mở lại là thấy tiếp.",
            "Mở lại",
            "Đóng cửa sổ",
        ]
    } else {
        [
            "This window has crashed",
            "The page inside stopped twice in a row. Your unsaved changes are kept and come back when you reopen it.",
            "Reopen",
            "Close window",
        ]
    };
    let webview = webview.clone();
    handle
        .dialog()
        .message(message)
        .title(title)
        .kind(MessageDialogKind::Error)
        .buttons(MessageDialogButtons::OkCancelCustom(
            reload.into(),
            close.into(),
        ))
        .parent(&webview.window())
        .show(move |reopen| {
            if reopen {
                let _ = webview.reload();
            } else {
                // No page is left to wait for.
                let _ = webview.window().destroy();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_that_keeps_dying_is_not_reopened_forever() {
        let reopened = Reopened::default();
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        assert!(reopened.again("main", start));
        assert!(!reopened.again("main", after(3)));
        assert!(reopened.again("other", after(3)));
        assert!(reopened.again("main", after(60)));
    }
}

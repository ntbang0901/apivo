//! Test chạy trong cửa sổ thật mà không hiện nó ra: chương trình chạy một đoạn JavaScript trong
//! trang, và đoạn đó gọi [`report`] để ghi lại những gì nó thấy.

use std::{env, fs};

use serde_json::{Value, json};
use tauri::{AppHandle, Manager, Webview, Wry, menu::MenuItemKind, plugin::TauriPlugin};

use crate::{
    arrivals,
    windows::{MAIN, Windows},
};

const PROBE: &str = "S1POST_SELFTEST";
const REPORT: &str = "S1POST_SELFTEST_REPORT";

/// Ghi lại lỗi ngay từ lúc trang bắt đầu tải.
const WATCH: &str = r"
    window.problems = [];
    const note = (kind, describe) => (event) => window.problems.push(kind + ': ' + describe(event));
    addEventListener('error', note('lỗi', (event) => event.message));
    addEventListener('unhandledrejection', note('lỗi', ({ reason }) => String(reason?.stack ?? reason)));
    addEventListener(
        'securitypolicyviolation',
        note('bị chặn', (event) => event.violatedDirective + ' ' + event.blockedURI),
        true,
    );
";

pub fn plugin() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::new("selftest")
        .js_init_script(WATCH.to_owned())
        .build()
}

/// Chỉ cửa sổ đầu tiên chạy đoạn thử. Nó xem những cửa sổ khác qua [`list_windows`].
pub fn start(webview: &Webview) {
    if webview.label() != MAIN {
        return;
    }
    let path = env::var(PROBE).expect("thiếu đoạn thử");
    let probe = fs::read_to_string(path).expect("không đọc được đoạn thử");
    webview.eval(probe).expect("không chạy được đoạn thử");
}

/// Như khi người dùng chọn một mục trên thanh menu.
#[tauri::command]
pub fn press_menu(app: AppHandle, id: String) {
    crate::on_menu(&app, &id);
}

/// Như khi hệ điều hành đưa link hay thư mục tới.
#[tauri::command]
pub fn arrive(app: AppHandle, given: Vec<String>) {
    arrivals::receive(&app, given);
}

#[tauri::command]
pub fn list_windows(app: AppHandle) -> Vec<Value> {
    let front = app.state::<Windows>().front();
    let windows = app.webview_windows().into_values();
    let mut found: Vec<_> = windows
        .map(|window| {
            json!({
                "label": window.label(),
                "title": window.title().unwrap_or_default(),
                "visible": window.is_visible().unwrap_or_default(),
                "front": front.as_deref() == Some(window.label()),
            })
        })
        .collect();
    found.sort_by_key(|window| window["label"].to_string());
    found
}

#[tauri::command]
pub fn report(app: AppHandle, mut found: Value) {
    let menus = app.menu().and_then(|menu| menu.items().ok());
    found["menu"] = menus.unwrap_or_default().iter().map(describe).collect();
    let path = env::var(REPORT).expect("thiếu chỗ ghi báo cáo");
    fs::write(path, found.to_string()).expect("không ghi được báo cáo");
}

fn describe(item: &MenuItemKind<Wry>) -> Value {
    match item {
        MenuItemKind::Submenu(menu) => json!({
            "title": menu.text().unwrap_or_default(),
            "items": menu.items().unwrap_or_default().iter().map(describe).collect::<Value>(),
        }),
        MenuItemKind::MenuItem(item) => json!(item.text().unwrap_or_default()),
        MenuItemKind::Predefined(item) => json!(item.text().unwrap_or_default()),
        _ => Value::Null,
    }
}

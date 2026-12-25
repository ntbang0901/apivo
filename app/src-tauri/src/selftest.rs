//! Test chạy trong cửa sổ thật mà không hiện nó ra: chương trình chạy một đoạn JavaScript trong
//! trang, và đoạn đó gọi [`report`] để ghi lại những gì nó thấy.

use std::{env, fs};

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Webview, Wry, menu::MenuItemKind, plugin::TauriPlugin};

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

pub fn start(webview: &Webview) {
    let path = env::var(PROBE).expect("thiếu đoạn thử");
    let probe = fs::read_to_string(path).expect("không đọc được đoạn thử");
    webview.eval(probe).expect("không chạy được đoạn thử");
}

/// Như khi người dùng chọn một mục trên thanh menu.
#[tauri::command]
pub fn press_menu(app: AppHandle, id: String) {
    app.emit("menu", id).expect("không gửi được sự kiện");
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

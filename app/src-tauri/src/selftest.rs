//! Tests that run in a real window without showing it: the program runs a piece of JavaScript in the
//! page, which calls [`report`] to record what it saw.

use std::{env, fs};

use serde_json::{Value, json};
use tauri::{AppHandle, Manager, Webview, Wry, menu::MenuItemKind, plugin::TauriPlugin};

use crate::{
    arrivals,
    windows::{MAIN, Windows},
};

const PROBE: &str = "S1POST_SELFTEST";
const REPORT: &str = "S1POST_SELFTEST_REPORT";

/// Records errors from the moment the page starts loading.
const WATCH: &str = r"
    window.problems = [];
    const note = (kind, describe) => (event) => window.problems.push(kind + ': ' + describe(event));
    addEventListener('error', note('error', (event) => event.message));
    addEventListener('unhandledrejection', note('error', ({ reason }) => String(reason?.stack ?? reason)));
    addEventListener(
        'securitypolicyviolation',
        note('blocked', (event) => event.violatedDirective + ' ' + event.blockedURI),
        true,
    );
";

pub fn plugin() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::new("selftest")
        .js_init_script(WATCH.to_owned())
        .build()
}

/// Only the first window runs the probe. It looks at the other windows through [`list_windows`].
pub fn start(webview: &Webview) {
    if webview.label() != MAIN {
        return;
    }
    let path = env::var(PROBE).expect("no probe given");
    let probe = fs::read_to_string(path).expect("cannot read the probe");
    webview.eval(probe).expect("cannot run the probe");
}

/// Like the user picking an item on the menu bar.
#[tauri::command]
pub fn press_menu(app: AppHandle, id: String) {
    crate::on_menu(&app, &id);
}

/// Like the operating system handing over a link or a folder.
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
    let path = env::var(REPORT).expect("no place given for the report");
    fs::write(path, found.to_string()).expect("cannot write the report");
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

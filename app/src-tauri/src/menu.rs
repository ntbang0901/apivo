//! Thanh menu của macOS. Cả app chỉ có một thanh mà mỗi cửa sổ có menu riêng, nên thanh này luôn theo
//! cửa sổ đang dùng.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde::Deserialize;
use tauri::{
    AppHandle, Manager, Wry,
    menu::{Menu as Bar, MenuItem, PredefinedMenuItem as Predefined, Submenu},
};

use crate::windows::Windows;

/// Mục do phần Rust tự lo: trang bị treo thì ⌘Q vẫn phải tắt được app.
pub const QUIT: &str = "quit";

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Menu {
    id: String,
    title: String,
    entries: Vec<Entry>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
enum Entry {
    /// Đường kẻ, giao diện ghi là `-`.
    Line(String),
    System {
        system: System,
        label: String,
    },
    Command {
        id: String,
        label: String,
        /// Dạng `Mod+Shift+P`.
        shortcut: Option<String>,
        enabled: bool,
    },
}

/// Mục mà macOS tự biết phải làm gì.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
enum System {
    About,
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Fullscreen,
    Minimize,
    Zoom,
    BringAllToFront,
}

#[derive(Default)]
pub struct MenuBar(Mutex<Bars>);

#[derive(Default)]
struct Bars {
    by_window: HashMap<String, Vec<Menu>>,
    drawn: Option<Vec<Menu>>,
}

impl MenuBar {
    pub fn set(&self, label: &str, menus: Vec<Menu>) {
        self.bars().by_window.insert(label.to_owned(), menus);
    }

    pub fn drop_window(&self, label: &str) {
        self.bars().by_window.remove(label);
    }

    /// Menu phải vẽ lại khi `front` là cửa sổ đang dùng. `None` khi thanh menu đã đúng.
    fn due(&self, front: Option<&str>) -> Option<Vec<Menu>> {
        let mut bars = self.bars();
        let menus = bars.by_window.get(front?)?.clone();
        if bars.drawn.as_ref() == Some(&menus) {
            return None;
        }
        bars.drawn = Some(menus.clone());
        Some(menus)
    }

    fn bars(&self) -> MutexGuard<'_, Bars> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Vẽ lại thanh menu nếu cần.
pub fn refresh(handle: &AppHandle) {
    let target = handle.clone();
    // Tính và vẽ cùng trên luồng chính, nên hai cửa sổ đổi cùng lúc thì menu sau cùng vẫn đúng.
    let _ = handle.run_on_main_thread(move || {
        let front = target.state::<Windows>().front();
        if let Some(menus) = target.state::<MenuBar>().due(front.as_deref()) {
            // Menu hỏng thì phím tắt và bảng lệnh vẫn còn, nên không làm phiền người dùng.
            let _ = draw(&target, &menus);
        }
    });
}

fn draw(handle: &AppHandle, menus: &[Menu]) -> tauri::Result<()> {
    let bar = Bar::new(handle)?;
    let mut parts = Vec::new();
    for Menu { id, title, entries } in menus {
        let part = Submenu::with_id(handle, id, title, true)?;
        for entry in entries {
            append(handle, &part, entry)?;
        }
        bar.append(&part)?;
        parts.push(part);
    }
    handle.set_menu(bar)?;
    #[cfg(target_os = "macos")]
    for part in parts {
        match part.id().as_ref() {
            "window" => part.set_as_windows_menu_for_nsapp()?,
            "help" => part.set_as_help_menu_for_nsapp()?,
            _ => {}
        }
    }
    Ok(())
}

fn append(handle: &AppHandle, part: &Submenu<Wry>, entry: &Entry) -> tauri::Result<()> {
    match entry {
        Entry::Line(_) => part.append(&Predefined::separator(handle)?),
        Entry::System { system, label } => match system {
            System::Quit => part.append(&command(handle, QUIT, label, Some("CmdOrCtrl+Q"), true)?),
            system => part.append(&predefined(handle, *system, label)?),
        },
        Entry::Command {
            id,
            label,
            shortcut,
            enabled,
        } => {
            let keys = shortcut
                .as_ref()
                .map(|keys| keys.replace("Mod", "CmdOrCtrl"));
            part.append(&command(handle, id, label, keys.as_deref(), *enabled)?)
        }
    }
}

fn command(
    handle: &AppHandle,
    id: &str,
    label: &str,
    keys: Option<&str>,
    enabled: bool,
) -> tauri::Result<MenuItem<Wry>> {
    // Có phím mà macOS không ghi được lên menu. Mục đó vẫn phải có mặt, chỉ là không kèm phím.
    MenuItem::with_id(handle, id, label, enabled, keys)
        .or_else(|_| MenuItem::with_id(handle, id, label, enabled, None::<&str>))
}

fn predefined(handle: &AppHandle, item: System, label: &str) -> tauri::Result<Predefined<Wry>> {
    let text = Some(label);
    match item {
        System::About => Predefined::about(handle, text, None),
        System::Services => Predefined::services(handle, text),
        System::Hide => Predefined::hide(handle, text),
        System::HideOthers => Predefined::hide_others(handle, text),
        System::ShowAll => Predefined::show_all(handle, text),
        System::Quit => Predefined::quit(handle, text),
        System::Undo => Predefined::undo(handle, text),
        System::Redo => Predefined::redo(handle, text),
        System::Cut => Predefined::cut(handle, text),
        System::Copy => Predefined::copy(handle, text),
        System::Paste => Predefined::paste(handle, text),
        System::SelectAll => Predefined::select_all(handle, text),
        System::Fullscreen => Predefined::fullscreen(handle, text),
        System::Minimize => Predefined::minimize(handle, text),
        System::Zoom => Predefined::zoom(handle, text),
        System::BringAllToFront => Predefined::bring_all_to_front(handle, text),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn menus(label: &str) -> Vec<Menu> {
        let entries = json!([
            { "system": "About", "label": "Giới thiệu" },
            "-",
            { "id": "send", "label": label, "shortcut": "Mod+Enter", "enabled": true },
            { "id": "stop", "label": "Dừng", "enabled": false },
        ]);
        serde_json::from_value(json!([{ "id": "app", "title": "s1post", "entries": entries }]))
            .unwrap()
    }

    #[test]
    fn the_bar_follows_the_window_in_use() {
        let bar = MenuBar::default();
        bar.set("main", menus("Gửi"));
        assert_eq!(bar.due(Some("main")), Some(menus("Gửi")));
        bar.set("w-1", menus("Dừng gửi"));
        assert_eq!(bar.due(Some("main")), None);
        assert_eq!(bar.due(Some("w-1")), Some(menus("Dừng gửi")));
        assert_eq!(bar.due(Some("main")), Some(menus("Gửi")));
    }

    #[test]
    fn nothing_is_redrawn_when_the_menus_look_the_same() {
        let bar = MenuBar::default();
        bar.set("main", menus("Gửi"));
        bar.set("w-1", menus("Gửi"));
        assert!(bar.due(Some("main")).is_some());
        assert_eq!(bar.due(Some("w-1")), None);
        assert_eq!(bar.due(Some("main")), None);
    }

    #[test]
    fn a_window_without_menus_yet_leaves_the_bar_alone() {
        let bar = MenuBar::default();
        bar.set("main", menus("Gửi"));
        assert!(bar.due(Some("main")).is_some());
        assert_eq!(bar.due(Some("w-1")), None);
        assert_eq!(bar.due(None), None);
        bar.drop_window("main");
        assert_eq!(bar.due(Some("main")), None);
    }
}

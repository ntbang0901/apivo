//! macOS menu bar. The app has a single bar but each window has its own menus, so the bar always
//! follows the window in use.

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

/// Item handled in Rust: ⌘Q must still quit when the page is hung.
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
    /// A separator, written `-` by the UI.
    Line(String),
    System {
        system: System,
        label: String,
    },
    Command {
        id: String,
        label: String,
        /// In the form `Mod+Shift+P`.
        shortcut: Option<String>,
        enabled: bool,
    },
}

/// Items macOS already knows how to handle.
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

    /// The menus to draw when `front` is the window in use. `None` when the bar is already right.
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

/// Redraws the menu bar when needed.
pub fn refresh(handle: &AppHandle) {
    let target = handle.clone();
    // Computed and drawn on the main thread, so the last of two simultaneous changes still wins.
    let _ = handle.run_on_main_thread(move || {
        let front = target.state::<Windows>().front();
        if let Some(menus) = target.state::<MenuBar>().due(front.as_deref()) {
            // Shortcuts and the command palette still work if the menu fails, so do not bother the user.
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
    // macOS cannot show some keys on a menu. The item must still be there, just without the key.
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
            { "system": "About", "label": "About" },
            "-",
            { "id": "send", "label": label, "shortcut": "Mod+Enter", "enabled": true },
            { "id": "stop", "label": "Stop", "enabled": false },
        ]);
        serde_json::from_value(json!([{ "id": "app", "title": "apivo", "entries": entries }]))
            .unwrap()
    }

    #[test]
    fn the_bar_follows_the_window_in_use() {
        let bar = MenuBar::default();
        bar.set("main", menus("Send"));
        assert_eq!(bar.due(Some("main")), Some(menus("Send")));
        bar.set("w-1", menus("Stop sending"));
        assert_eq!(bar.due(Some("main")), None);
        assert_eq!(bar.due(Some("w-1")), Some(menus("Stop sending")));
        assert_eq!(bar.due(Some("main")), Some(menus("Send")));
    }

    #[test]
    fn nothing_is_redrawn_when_the_menus_look_the_same() {
        let bar = MenuBar::default();
        bar.set("main", menus("Send"));
        bar.set("w-1", menus("Send"));
        assert!(bar.due(Some("main")).is_some());
        assert_eq!(bar.due(Some("w-1")), None);
        assert_eq!(bar.due(Some("main")), None);
    }

    #[test]
    fn a_window_without_menus_yet_leaves_the_bar_alone() {
        let bar = MenuBar::default();
        bar.set("main", menus("Send"));
        assert!(bar.due(Some("main")).is_some());
        assert_eq!(bar.due(Some("w-1")), None);
        assert_eq!(bar.due(None), None);
        bar.drop_window("main");
        assert_eq!(bar.due(Some("main")), None);
    }
}

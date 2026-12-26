//! Cửa sổ nào đang mở workspace nào, và cửa sổ nào vừa được dùng.
//!
//! Phần ruột đếm số cửa sổ đang dùng một workspace để biết lúc nào thì dọn. Trang bị đóng hay bị tải
//! lại không kịp tự trả phần của nó, nên những gì nó giữ được ghi ở đây để trả thay.

use std::{
    fs, mem,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde_json::Value;

/// Cửa sổ đầu tiên, khai trong `tauri.conf.json`.
pub const MAIN: &str = "main";

pub struct Windows(Mutex<State>);

struct State {
    /// Cửa sổ vừa được dùng đứng cuối.
    seats: Vec<Seat>,
    made: usize,
}

#[derive(Default)]
struct Seat {
    label: String,
    shown: bool,
    /// Mới tạo, chưa biết rồi sẽ mở workspace nào.
    starting: bool,
    open: Vec<Held>,
    /// Những gì trang trước khi tải lại đã mở. Trả ngay thì terminal của workspace bị tắt trước khi
    /// trang mới kịp vào lại.
    left: Vec<Held>,
    /// Link và thư mục mà trang chưa lấy.
    arrivals: Vec<String>,
}

struct Held {
    id: String,
    folder: PathBuf,
}

impl Held {
    /// Đọc từ câu trả lời của `workspace.open` và `workspace.create`.
    fn read(result: &Value) -> Option<Self> {
        Some(Self {
            id: result["id"].as_str()?.to_owned(),
            folder: real(Path::new(result["path"].as_str()?)),
        })
    }
}

/// Cùng một thư mục thì cùng một đường dẫn, dù tới đó qua lối tắt nào.
fn real(folder: &Path) -> PathBuf {
    fs::canonicalize(folder).unwrap_or_else(|_| folder.to_owned())
}

fn ids(held: Vec<Held>) -> Vec<String> {
    held.into_iter().map(|held| held.id).collect()
}

impl Default for Windows {
    fn default() -> Self {
        let main = Seat {
            label: MAIN.to_owned(),
            ..Seat::default()
        };
        Self(Mutex::new(State {
            seats: vec![main],
            made: 0,
        }))
    }
}

impl State {
    fn at(&self, label: &str) -> Option<usize> {
        self.seats.iter().position(|seat| seat.label == label)
    }

    fn seat(&mut self, label: &str) -> Option<&mut Seat> {
        self.seats.iter_mut().find(|seat| seat.label == label)
    }

    /// Cửa sổ dùng gần đây nhất trong những cửa sổ như vậy.
    fn latest(&self, suits: impl Fn(&Seat) -> bool) -> Option<String> {
        let seat = self.seats.iter().rev().find(|seat| suits(seat))?;
        Some(seat.label.clone())
    }
}

impl Windows {
    /// Chỗ cho một cửa sổ sắp mở. Trả về tên của nó.
    pub fn add(&self) -> String {
        let mut state = self.state();
        state.made += 1;
        let label = format!("w-{}", state.made);
        state.seats.push(Seat {
            label: label.clone(),
            starting: true,
            ..Seat::default()
        });
        label
    }

    /// Cửa sổ đã đóng. Trả về những workspace nó còn giữ.
    pub fn remove(&self, label: &str) -> Vec<String> {
        let mut state = self.state();
        let Some(at) = state.at(label) else {
            return Vec::new();
        };
        let Seat { open, left, .. } = state.seats.remove(at);
        ids(open.into_iter().chain(left).collect())
    }

    /// `true` ở lần đầu cửa sổ được hiện ra.
    pub fn show_once(&self, label: &str) -> bool {
        let mut state = self.state();
        state
            .seat(label)
            .is_some_and(|seat| !mem::replace(&mut seat.shown, true))
    }

    pub fn is_shown(&self, label: &str) -> bool {
        self.state().seat(label).is_some_and(|seat| seat.shown)
    }

    pub fn bring_forward(&self, label: &str) {
        let mut state = self.state();
        if let Some(at) = state.at(label) {
            let seat = state.seats.remove(at);
            state.seats.push(seat);
        }
    }

    pub fn front(&self) -> Option<String> {
        self.state().latest(|_| true)
    }

    /// Cửa sổ đang ở màn hình chào, chưa mở workspace nào.
    pub fn idle(&self) -> Option<String> {
        self.state().latest(|seat| {
            !seat.starting
                && seat.open.is_empty()
                && seat.left.is_empty()
                && seat.arrivals.is_empty()
        })
    }

    /// Ghi lại một lời gọi vừa xong. Trả về workspace phải trả ngay, khi cửa sổ đã đóng trước lúc
    /// workspace đó mở xong.
    pub fn note(
        &self,
        label: &str,
        workspace: Option<&str>,
        method: &str,
        result: &Value,
    ) -> Option<String> {
        match method {
            "workspace.open" | "workspace.create" => {
                let held = Held::read(result)?;
                let mut state = self.state();
                let Some(seat) = state.seat(label) else {
                    return Some(held.id);
                };
                seat.starting = false;
                seat.open.push(held);
            }
            "workspace.close" => {
                let mut state = self.state();
                let open = &mut state.seat(label)?.open;
                let at = open
                    .iter()
                    .position(|held| Some(held.id.as_str()) == workspace)?;
                open.remove(at);
            }
            _ => {}
        }
        None
    }

    /// Trang bắt đầu tải lại.
    pub fn reload(&self, label: &str) {
        if let Some(seat) = self.state().seat(label) {
            seat.left.append(&mut seat.open);
        }
    }

    /// Trang đã mở xong. Trả về những workspace mà trang trước để lại.
    pub fn settle(&self, label: &str) -> Vec<String> {
        let mut state = self.state();
        let Some(seat) = state.seat(label) else {
            return Vec::new();
        };
        seat.starting = false;
        ids(mem::take(&mut seat.left))
    }

    /// Workspace đã bị xóa nên không còn gì để trả.
    pub fn forget(&self, workspace: &str) {
        for seat in &mut self.state().seats {
            seat.open.retain(|held| held.id != workspace);
            seat.left.retain(|held| held.id != workspace);
        }
    }

    pub fn with_workspace(&self, id: &str) -> Option<String> {
        self.holding(|held| held.id == id)
    }

    pub fn with_folder(&self, folder: &Path) -> Option<String> {
        let folder = real(folder);
        self.holding(|held| held.folder == folder)
    }

    fn holding(&self, suits: impl Fn(&Held) -> bool) -> Option<String> {
        self.state()
            .latest(|seat| seat.open.iter().chain(&seat.left).any(&suits))
    }

    /// Để lại một link hay thư mục cho trang của cửa sổ này. `false` khi cửa sổ không còn.
    pub fn leave(&self, label: &str, given: String) -> bool {
        let mut state = self.state();
        let Some(seat) = state.seat(label) else {
            return false;
        };
        seat.arrivals.push(given);
        true
    }

    pub fn take(&self, label: &str) -> Vec<String> {
        let mut state = self.state();
        state
            .seat(label)
            .map(|seat| mem::take(&mut seat.arrivals))
            .unwrap_or_default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const NONE: [&str; 0] = [];

    impl Windows {
        fn opens(&self, label: &str, id: &str) -> Option<String> {
            let result = json!({ "id": id, "path": format!("/nha/{id}") });
            self.note(label, None, "workspace.open", &result)
        }

        fn closes(&self, label: &str, id: &str) {
            let left = self.note(label, Some(id), "workspace.close", &Value::Null);
            assert_eq!(left, None);
        }
    }

    #[test]
    fn a_closed_window_gives_back_everything_it_still_held() {
        let windows = Windows::default();
        windows.opens(MAIN, "a");
        windows.opens(MAIN, "b");
        windows.closes(MAIN, "a");
        assert_eq!(windows.remove(MAIN), ["b"]);
        assert_eq!(windows.remove(MAIN), NONE);
    }

    #[test]
    fn opening_the_same_workspace_twice_is_given_back_twice() {
        let windows = Windows::default();
        windows.opens(MAIN, "a");
        windows.opens(MAIN, "a");
        assert_eq!(windows.remove(MAIN), ["a", "a"]);
    }

    #[test]
    fn a_new_workspace_is_held_like_an_opened_one() {
        let windows = Windows::default();
        let made = json!({ "id": "moi", "path": "/nha/moi" });
        windows.note(MAIN, None, "workspace.create", &made);
        assert_eq!(windows.remove(MAIN), ["moi"]);
    }

    #[test]
    fn a_reloaded_page_keeps_its_workspace_until_the_new_page_is_ready() {
        let windows = Windows::default();
        windows.opens(MAIN, "a");
        windows.reload(MAIN);
        assert_eq!(windows.with_workspace("a").as_deref(), Some(MAIN));
        windows.opens(MAIN, "a");
        assert_eq!(windows.settle(MAIN), ["a"]);
        assert_eq!(windows.settle(MAIN), NONE);
        assert_eq!(windows.remove(MAIN), ["a"]);
    }

    #[test]
    fn closing_while_a_reload_is_going_on_gives_back_both_pages() {
        let windows = Windows::default();
        windows.opens(MAIN, "a");
        windows.reload(MAIN);
        windows.opens(MAIN, "b");
        assert_eq!(windows.remove(MAIN), ["b", "a"]);
    }

    #[test]
    fn a_workspace_that_opens_after_its_window_is_gone_is_given_back_at_once() {
        let windows = Windows::default();
        windows.remove(MAIN);
        assert_eq!(windows.opens(MAIN, "a").as_deref(), Some("a"));
    }

    #[test]
    fn a_deleted_workspace_is_not_given_back() {
        let windows = Windows::default();
        windows.opens(MAIN, "a");
        windows.reload(MAIN);
        windows.opens(MAIN, "a");
        windows.forget("a");
        assert_eq!(windows.settle(MAIN), NONE);
        assert_eq!(windows.remove(MAIN), NONE);
    }

    #[test]
    fn every_window_has_its_own_label() {
        let windows = Windows::default();
        let [first, second] = [windows.add(), windows.add()];
        assert_eq!([first.as_str(), &second], ["w-1", "w-2"]);
        windows.remove(&second);
        assert_eq!(windows.add(), "w-3");
    }

    #[test]
    fn the_front_window_is_the_one_used_last() {
        let windows = Windows::default();
        assert_eq!(windows.front().as_deref(), Some(MAIN));
        let second = windows.add();
        assert_eq!(windows.front(), Some(second.clone()));
        windows.bring_forward(MAIN);
        assert_eq!(windows.front().as_deref(), Some(MAIN));
        windows.remove(MAIN);
        assert_eq!(windows.front(), Some(second));
    }

    #[test]
    fn a_window_is_shown_only_once() {
        let windows = Windows::default();
        assert!(windows.show_once(MAIN));
        assert!(!windows.show_once(MAIN));
        assert!(!windows.show_once("w-9"));
    }

    #[test]
    fn a_workspace_open_in_two_windows_is_found_in_the_one_used_last() {
        let windows = Windows::default();
        windows.opens(MAIN, "a");
        let second = windows.add();
        windows.opens(&second, "a");
        assert_eq!(windows.with_workspace("a"), Some(second.clone()));
        windows.bring_forward(MAIN);
        assert_eq!(windows.with_workspace("a").as_deref(), Some(MAIN));
        assert_eq!(windows.with_workspace("b"), None);
    }

    #[test]
    fn a_folder_is_recognised_however_it_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("cửa hàng");
        fs::create_dir(&folder).unwrap();
        let windows = Windows::default();
        let result = json!({ "id": "a", "path": folder });
        windows.note(MAIN, None, "workspace.open", &result);
        let winding = dir.path().join("cửa hàng/../cửa hàng");
        assert_eq!(windows.with_folder(&winding).as_deref(), Some(MAIN));
        assert_eq!(windows.with_folder(dir.path()), None);
    }

    #[test]
    fn a_window_that_is_still_starting_is_not_idle() {
        let windows = Windows::default();
        assert_eq!(windows.idle().as_deref(), Some(MAIN));
        windows.opens(MAIN, "a");
        assert_eq!(windows.idle(), None);
        let second = windows.add();
        assert_eq!(windows.idle(), None);
        // Trang mở xong mà không giữ workspace nào thì đang ở màn hình chào.
        windows.settle(&second);
        assert_eq!(windows.idle(), Some(second));
    }

    #[test]
    fn what_arrives_waits_for_its_window() {
        let windows = Windows::default();
        assert!(windows.leave(MAIN, "một".to_owned()));
        assert!(windows.leave(MAIN, "hai".to_owned()));
        assert!(!windows.leave("w-9", "ba".to_owned()));
        assert_eq!(windows.take(MAIN), ["một", "hai"]);
        assert_eq!(windows.take(MAIN), NONE);
    }
}

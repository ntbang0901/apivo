//! Link `s1post://` và thư mục mà hệ điều hành đưa tới: bấm một link ở app khác, thả thư mục lên biểu
//! tượng ở Dock, hoặc gõ `s1post open .`.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, Url};

use crate::{engine::Engine, frame, windows::Windows};

const SCHEME: &str = "s1post";

/// Tham số dòng lệnh, không tính tên chương trình.
pub fn from_args(args: &[String], folder: &Path) -> Vec<String> {
    let read = |given: &String| match Url::parse(given) {
        // Tên ổ đĩa của Windows cũng đọc được thành scheme.
        Ok(url) if url.scheme().len() > 1 => from_url(&url),
        _ => Some(plain(&folder.join(given))),
    };
    args.iter()
        .filter(|given| !given.starts_with('-'))
        .filter_map(read)
        .collect()
}

pub fn from_urls(urls: &[Url]) -> Vec<String> {
    urls.iter().filter_map(from_url).collect()
}

fn from_url(url: &Url) -> Option<String> {
    match url.scheme() {
        SCHEME => Some(url.to_string()),
        "file" => Some(plain(&url.to_file_path().ok()?)),
        _ => None,
    }
}

/// Bỏ dấu `.` và gạch chéo thừa.
fn plain(path: &Path) -> String {
    path.components().collect::<PathBuf>().display().to_string()
}

/// Workspace mà link chỉ tới. `None` khi đây không phải link của app.
fn workspace_in(given: &str) -> Option<String> {
    let url = Url::parse(given)
        .ok()
        .filter(|url| url.scheme() == SCHEME)?;
    let mut parts = url.query_pairs();
    let (_, id) = parts.find(|(name, _)| name == "workspace")?;
    Some(id.into_owned())
}

/// Đưa từng thứ tới đúng cửa sổ của nó.
pub fn receive(handle: &AppHandle, given: Vec<String>) {
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        for one in given {
            deliver(&handle, one).await;
        }
    });
}

async fn deliver(handle: &AppHandle, given: String) {
    let windows = handle.state::<Windows>();
    let is_link = given.starts_with(&format!("{SCHEME}:"));
    let label = if is_link {
        workspace_in(&given)
            .and_then(|id| windows.with_workspace(&id))
            .or_else(|| windows.front())
    } else {
        let root = workspace_around(handle, &given).await;
        if let Some(label) = windows.with_folder(&root) {
            return frame::show(handle, &label);
        }
        // Không lấy chỗ của một cửa sổ đang có việc.
        windows.idle()
    };
    if let Some(label) = label
        && windows.leave(&label, given.clone())
    {
        // Trang chưa tải xong thì không nghe được tin này, và nó tự lấy ngay khi mở.
        let _ = handle.emit_to(&label, "arrived", ());
        frame::show(handle, &label);
    } else if let Err(error) = frame::open(handle, &given) {
        eprintln!("không mở được cửa sổ: {error}");
    }
}

/// Thư mục con của một workspace thì được coi là chính workspace đó.
async fn workspace_around(handle: &AppHandle, folder: &str) -> PathBuf {
    let found = match handle.state::<Engine>().open(handle) {
        Ok(app) => {
            let params = json!({ "path": folder });
            app.call(None, "workspace.inspect", params).await.ok()
        }
        Err(_) => None,
    };
    let found = found.unwrap_or(Value::Null);
    let outer = found["inside"].as_str();
    match outer {
        Some(outer) if found["isWorkspace"] != true => outer.into(),
        _ => folder.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(given: &[&str]) -> Vec<String> {
        let given: Vec<_> = given.iter().map(|&one| one.to_owned()).collect();
        from_args(&given, Path::new("/nha/toi"))
    }

    #[test]
    fn a_folder_on_the_command_line_starts_from_where_it_was_typed() {
        assert_eq!(args(&["."]), ["/nha/toi"]);
        assert_eq!(args(&["cửa hàng", "/khac"]), ["/nha/toi/cửa hàng", "/khac"]);
        assert_eq!(args(&["../anh"]), ["/nha/toi/../anh"]);
    }

    #[test]
    fn flags_of_the_system_are_not_folders() {
        assert_eq!(args(&["-psn_0_1234", "--no-sandbox"]), [""; 0]);
    }

    #[test]
    fn a_link_is_passed_on_as_it_is() {
        let link = "s1post://open?workspace=w1&item=i1";
        assert_eq!(args(&[link]), [link]);
        assert_eq!(from_urls(&[Url::parse(link).unwrap()]), [link]);
    }

    #[test]
    fn a_file_url_becomes_a_path() {
        let url = Url::parse("file:///nha/c%E1%BB%ADa%20h%C3%A0ng/").unwrap();
        assert_eq!(from_urls(std::slice::from_ref(&url)), ["/nha/cửa hàng"]);
        assert_eq!(args(&[url.as_str()]), ["/nha/cửa hàng"]);
    }

    #[test]
    fn other_addresses_are_ignored() {
        assert_eq!(
            from_urls(&[Url::parse("https://a.test/").unwrap()]),
            [""; 0]
        );
        assert_eq!(args(&["https://a.test/"]), [""; 0]);
    }

    #[test]
    fn a_link_names_its_workspace() {
        let link = "s1post://open?item=i1&workspace=w%201";
        assert_eq!(workspace_in(link).as_deref(), Some("w 1"));
        assert_eq!(workspace_in("s1post://open?item=i1"), None);
        assert_eq!(workspace_in("/nha/toi"), None);
    }
}

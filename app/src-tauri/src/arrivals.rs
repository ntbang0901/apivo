//! `apivo://` links and folders handed over by the operating system: clicking a link in another app,
//! dropping a folder on the Dock icon, or typing `apivo open .`.

use std::path::{Path, PathBuf};

use apivo_core::is_link_scheme;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, Url};

use crate::{engine::Engine, frame, windows::Windows};

/// Command line arguments, without the program name.
pub fn from_args(args: &[String], folder: &Path) -> Vec<String> {
    let read = |given: &String| match Url::parse(given) {
        // A Windows drive letter also parses as a scheme.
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
        own if is_link_scheme(own) => Some(url.to_string()),
        "file" => Some(plain(&url.to_file_path().ok()?)),
        _ => None,
    }
}

/// Removes `.` segments and extra slashes.
fn plain(path: &Path) -> String {
    path.components().collect::<PathBuf>().display().to_string()
}

/// The workspace a link points at. `None` when it is not one of the app's links.
fn workspace_in(given: &str) -> Option<String> {
    let url = Url::parse(given)
        .ok()
        .filter(|url| is_link_scheme(url.scheme()))?;
    let mut parts = url.query_pairs();
    let (_, id) = parts.find(|(name, _)| name == "workspace")?;
    Some(id.into_owned())
}

/// Takes each item to the window that should handle it.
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
    let is_link = Url::parse(&given).is_ok_and(|url| is_link_scheme(url.scheme()));
    let label = if is_link {
        workspace_in(&given)
            .and_then(|id| windows.with_workspace(&id))
            .or_else(|| windows.front())
    } else {
        let root = workspace_around(handle, &given).await;
        if let Some(label) = windows.with_folder(&root) {
            return frame::show(handle, &label);
        }
        // Do not take over a window that is busy.
        windows.idle()
    };
    if let Some(label) = label
        && windows.leave(&label, given.clone())
    {
        // A page that has not loaded cannot hear this, and fetches it itself once open.
        let _ = handle.emit_to(&label, "arrived", ());
        frame::show(handle, &label);
    } else if let Err(error) = frame::open(handle, &given) {
        eprintln!("could not open a window: {error}");
    }
}

/// A folder inside a workspace counts as that workspace.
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
        from_args(&given, Path::new("/home/me"))
    }

    #[test]
    fn a_folder_on_the_command_line_starts_from_where_it_was_typed() {
        assert_eq!(args(&["."]), ["/home/me"]);
        assert_eq!(
            args(&["cửa hàng", "/other"]),
            ["/home/me/cửa hàng", "/other"]
        );
        assert_eq!(args(&["../pics"]), ["/home/me/../pics"]);
    }

    #[test]
    fn flags_of_the_system_are_not_folders() {
        assert_eq!(args(&["-psn_0_1234", "--no-sandbox"]), [""; 0]);
    }

    #[test]
    fn a_link_is_passed_on_as_it_is() {
        let link = "apivo://open?workspace=w1&item=i1";
        assert_eq!(args(&[link]), [link]);
        assert_eq!(from_urls(&[Url::parse(link).unwrap()]), [link]);
    }

    #[test]
    fn a_file_url_becomes_a_path() {
        let url = Url::parse("file:///home/c%E1%BB%ADa%20h%C3%A0ng/").unwrap();
        assert_eq!(from_urls(std::slice::from_ref(&url)), ["/home/cửa hàng"]);
        assert_eq!(args(&[url.as_str()]), ["/home/cửa hàng"]);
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
        assert_eq!(
            workspace_in("s1post://open?workspace=w1&item=i1").as_deref(),
            Some("w1")
        );
        let link = "apivo://open?item=i1&workspace=w%201";
        assert_eq!(workspace_in(link).as_deref(), Some("w 1"));
        assert_eq!(workspace_in("apivo://open?item=i1"), None);
        assert_eq!(workspace_in("/home/me"), None);
    }
}

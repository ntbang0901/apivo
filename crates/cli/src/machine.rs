//! Chỗ app giữ dữ liệu của máy này, để dòng lệnh dùng chung với nó.

use std::{env, path::PathBuf};

use anyhow::{Context, Result};

/// App đọc cùng biến này.
const DATA: &str = "S1POST_DATA";
/// Bằng `identifier` trong `tauri.conf.json`, vì đó là tên thư mục dữ liệu của app.
const APP: &str = "dev.s1post.desktop";

pub fn data_dir() -> Result<PathBuf> {
    if let Some(dir) = env::var_os(DATA).filter(|dir| !dir.is_empty()) {
        return Ok(dir.into());
    }
    let home = || env::home_dir().context("không tìm thấy thư mục nhà");
    let given = |name: &str| env::var_os(name).map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support")
    } else if cfg!(windows) {
        given("APPDATA").context("không tìm thấy thư mục dữ liệu của app")?
    } else {
        match given("XDG_DATA_HOME").filter(|dir| dir.is_absolute()) {
            Some(dir) => dir,
            None => home()?.join(".local/share"),
        }
    };
    let dir = base.join(APP);
    // Bản đang phát triển không được đụng vào dữ liệu thật.
    Ok(if cfg!(debug_assertions) {
        dir.join("dev")
    } else {
        dir
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_and_the_app_share_one_folder() {
        let config = include_str!("../../../app/src-tauri/tauri.conf.json");
        let config: serde_json::Value = serde_json::from_str(config).unwrap();
        assert_eq!(config["identifier"], APP);
    }
}

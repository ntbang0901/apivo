//! Where the app keeps this machine's data, so the command line shares it.

use std::{env, path::PathBuf};

use anyhow::{Context, Result};

/// The app reads the same variable.
const DATA: &str = "S1POST_DATA";
/// Equals the `identifier` in `tauri.conf.json`, since that names the app data folder.
const APP: &str = "dev.s1post.desktop";

pub fn data_dir() -> Result<PathBuf> {
    if let Some(dir) = env::var_os(DATA).filter(|dir| !dir.is_empty()) {
        return Ok(dir.into());
    }
    let home = || env::home_dir().context("cannot find the home directory");
    let given = |name: &str| env::var_os(name).map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support")
    } else if cfg!(windows) {
        given("APPDATA").context("cannot find the app data folder")?
    } else {
        match given("XDG_DATA_HOME").filter(|dir| dir.is_absolute()) {
            Some(dir) => dir,
            None => home()?.join(".local/share"),
        }
    };
    let dir = base.join(APP);
    // A development build must not touch real data.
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

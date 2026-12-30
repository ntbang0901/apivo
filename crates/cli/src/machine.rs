//! Where the app keeps this machine's data, so the command line shares it.

use std::{path::PathBuf, time::Duration};

use anyhow::Result;
use apivo_core::env_var;
use apivo_local::home;

pub fn data_dir() -> Result<PathBuf> {
    let asked = env_var("DATA").map(PathBuf::from);
    let base = home::base_dir();
    Ok(home::data_dir(
        base.as_deref(),
        asked.as_deref(),
        cfg!(debug_assertions),
        Duration::ZERO,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_and_the_app_share_one_folder() {
        let config = include_str!("../../../app/src-tauri/tauri.conf.json");
        let config: serde_json::Value = serde_json::from_str(config).unwrap();
        assert_eq!(config["identifier"], home::FOLDER);
    }
}

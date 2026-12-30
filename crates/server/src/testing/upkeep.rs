//! Backups of a test server, and putting one back.

use std::{fs, path::Path};

use super::TestServer;
use crate::ops::{
    backup,
    restore::{self, Asked, Restored},
};

impl TestServer {
    /// Makes a backup into `file`, with the server running or not.
    pub fn back_up(&self, file: &Path) -> Result<backup::Made, String> {
        backup::make(self.data(), file, self.clock.now()).map_err(|error| error.to_string())
    }

    /// The disk dies: stops the server, empties its data folder, restores `file` and starts again.
    /// Backups kept in the data folder are left where they are.
    pub async fn lose_and_restore(
        &mut self,
        file: &Path,
        code: Option<&str>,
        revoke_keys: bool,
    ) -> Result<Restored, String> {
        self.stop().await;
        for entry in fs::read_dir(self.data()).expect("data folder").flatten() {
            if entry.file_name() == "backups" {
                continue;
            }
            let path = entry.path();
            match path.is_dir() {
                true => fs::remove_dir_all(path),
                false => fs::remove_file(path),
            }
            .expect("empty the data folder");
        }
        let asked = Asked {
            data: self.data().to_owned(),
            file: file.to_owned(),
            code: code.map(str::to_owned),
            revoke_keys,
            paused: false,
        };
        let restored =
            restore::restore(&asked, self.clock.now()).map_err(|error| error.to_string())?;
        self.pin = restored.invite.fingerprint.clone().unwrap_or_default();
        self.up().await;
        Ok(restored)
    }

    /// The same person over a new connection, as after the server's certificate changed.
    pub fn reconnect(&self, who: &super::Person) -> super::Person {
        super::Person {
            client: self.client(),
            ..who.clone()
        }
    }
}

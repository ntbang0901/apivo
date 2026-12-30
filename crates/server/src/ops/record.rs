//! What happened to the backups, kept beside the data so the command line can read it while the
//! server runs.

use std::{collections::BTreeMap, fs, path::Path};

use serde::{Deserialize, Serialize};

use crate::{data::open, door::error::Trouble};

pub const FILE: &str = "backup-record.json";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Record {
    /// Set when the last automatic backup, or opening it, failed. Cleared by the next success.
    pub failure: Option<Failure>,
    /// Backups that were opened as a restore would, with what came of it.
    pub tried: BTreeMap<String, Tried>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Failure {
    pub at: i64,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tried {
    pub at: i64,
    pub sound: bool,
}

impl Record {
    /// A damaged record is an empty one: the backups themselves are what counts.
    pub fn read(data: &Path) -> Self {
        fs::read(data.join(FILE))
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default()
    }

    pub fn write(&self, data: &Path) -> Result<(), Trouble> {
        let draft = data.join("backup-record.json.new");
        open::private_file(&draft, &serde_json::to_vec_pretty(self)?)?;
        fs::rename(draft, data.join(FILE))?;
        Ok(())
    }

    /// When a backup was last opened.
    pub fn last_try(&self) -> Option<i64> {
        self.tried.values().map(|one| one.at).max()
    }

    /// Whether the latest attempt to open one failed: then no older backup may be removed.
    pub fn is_broken(&self) -> bool {
        self.tried
            .values()
            .max_by_key(|one| one.at)
            .is_some_and(|one| !one.sound)
    }
}

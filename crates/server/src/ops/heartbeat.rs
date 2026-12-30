//! What a running server knows about itself, written to `status.json` once a minute so the command
//! line can read it without any lock.

use std::{fs, path::Path};

use apivo_wire::ServerProblem;
use serde::{Deserialize, Serialize};

use crate::{app::App, data::open, door::error::Trouble};

pub const FILE: &str = "status.json";
/// Two beats missed: whatever wrote it is gone.
const STALE: i64 = 150 * 1000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Heartbeat {
    pub version: String,
    pub at: i64,
    pub started_at: i64,
    /// Bytes of memory in use.
    pub memory: Option<u64>,
    /// Newest first.
    pub errors: Vec<ServerProblem>,
}

impl Heartbeat {
    pub fn of(app: &App) -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").into(),
            at: app.clock.now(),
            started_at: app.started_at,
            memory: memory(),
            errors: app.log.recent(),
        }
    }

    pub fn write(&self, data: &Path) -> Result<(), Trouble> {
        let draft = data.join("status.json.new");
        open::private_file(&draft, &serde_json::to_vec(self)?)?;
        fs::rename(draft, data.join(FILE))?;
        Ok(())
    }

    /// The beat of a server running now.
    pub fn read(data: &Path, now: i64) -> Option<Self> {
        let beat: Self = serde_json::from_slice(&fs::read(data.join(FILE)).ok()?).ok()?;
        (now - beat.at < STALE).then_some(beat)
    }

    /// On a gentle stop, so `status` does not call it running for another minute.
    pub fn remove(data: &Path) {
        let _ = fs::remove_file(data.join(FILE));
    }
}

#[cfg(target_os = "linux")]
fn memory() -> Option<u64> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?;
    let kilobytes: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kilobytes * 1024)
}

#[cfg(not(target_os = "linux"))]
fn memory() -> Option<u64> {
    None
}

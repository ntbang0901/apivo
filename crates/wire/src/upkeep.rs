//! How a server is doing and what it keeps, as whoever looks after it sees it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub version: String,
    /// Milliseconds since it started. `null` when no server is running.
    #[ts(type = "number | null")]
    pub running_for: Option<i64>,
    pub address: String,
    /// Bytes of memory the server holds. `null` where the system does not say.
    #[ts(type = "number | null")]
    pub memory: Option<i64>,
    #[ts(type = "number | null")]
    pub disk_free: Option<i64>,
    #[ts(type = "number | null")]
    pub disk_total: Option<i64>,
    /// Bytes of the databases and attached files.
    #[ts(type = "number")]
    pub data_bytes: i64,
    /// People with an account that can sign in.
    #[ts(type = "number")]
    pub people: i64,
    #[ts(type = "number")]
    pub workspaces: i64,
    pub backups: BackupState,
    /// The latest errors, newest first.
    pub errors: Vec<ServerProblem>,
    pub checks: Vec<HealthCheck>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackupState {
    /// Whether backups are made by themselves.
    pub automatic: bool,
    /// The folder on the server, as written there.
    pub folder: String,
    #[ts(type = "number")]
    pub bytes: i64,
    /// Newest first.
    pub files: Vec<BackupFile>,
    /// Why the last automatic backup failed, until one succeeds.
    pub failure: Option<ServerProblem>,
    /// When a backup was last copied away from the server.
    #[ts(type = "number | null")]
    pub left_at: Option<i64>,
    /// The reminder to copy backups away was not turned off.
    pub remind: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
pub struct BackupFile {
    pub name: String,
    #[ts(type = "number")]
    pub at: i64,
    #[ts(type = "number")]
    pub bytes: i64,
    /// What opening it as a restore would came to. `null` when it was not tried.
    pub sound: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
pub struct ServerProblem {
    #[ts(type = "number")]
    pub at: i64,
    pub message: String,
    /// The ID the caller was told, when a call caused it.
    pub request: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
pub struct HealthCheck {
    /// Stable name of what was checked.
    pub id: String,
    pub ok: bool,
    pub message: String,
    /// What to do about it. Only when not ok.
    pub fix: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum SettingFrom {
    Default,
    /// Written in `server.yaml`.
    File,
    /// Changed in the app.
    App,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, TS)]
pub struct Days {
    #[ts(type = "number")]
    pub days: i64,
    pub from: SettingFrom,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct ServerSettings {
    /// How long earlier versions and deleted items are kept.
    pub history: Days,
    pub audit: Days,
    /// A "stay signed in" session ends after this long without use.
    pub session_idle: Days,
    /// And never lives longer than this.
    pub session_max: Days,
    /// With `dryRun`: what the next cleanup would remove with this history.
    pub would_forget: Option<WouldForget>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
pub struct WouldForget {
    /// Earlier versions, those of the items below included.
    #[ts(type = "number")]
    pub versions: i64,
    /// Deleted items that could still be brought back.
    #[ts(type = "number")]
    pub items: i64,
    #[ts(type = "number")]
    pub workspaces: i64,
}

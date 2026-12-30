//! The people of a server and what they can open, as the app manages them.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct MemberInfo {
    pub id: String,
    pub login: String,
    pub name: String,
    /// `owner`, `teamManager`, `admin`, `developer` or empty.
    pub role: String,
    pub active: bool,
    /// Has chosen a password.
    pub joined: bool,
    /// Live sign-ins.
    #[ts(type = "number")]
    pub devices: i64,
    /// Milliseconds since 1970 of the latest call with any of their keys.
    #[ts(type = "number | null")]
    pub seen: Option<i64>,
    pub online: bool,
    /// The person asking.
    pub you: bool,
    /// Roles the person asking may give this one. Empty when the role cannot be changed.
    pub can_give: Vec<String>,
    pub can_turn_off: bool,
    pub can_reset: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Members {
    pub people: Vec<MemberInfo>,
    /// Roles the person asking may give to someone new.
    pub can_add: Vec<String>,
}

/// What someone needs to choose a password. The code is shown only this once.
#[derive(Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    pub login: String,
    pub link: String,
    pub code: String,
    #[ts(type = "number")]
    pub expires_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkspacePerson {
    pub id: String,
    pub login: String,
    pub name: String,
    /// A service account rather than a person.
    pub service: bool,
    /// The role given on this workspace: `viewer`, `editor`, `admin` or empty.
    pub role: String,
    /// Opens it without a role on it, as a team manager or an owner of the server.
    pub everything: bool,
    /// Single collections of it they have a role on.
    #[serde(default)]
    pub collections: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct CollectionName {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkspacePeople {
    /// `invited` or `team`.
    pub audience: String,
    /// What the whole team gets when the audience is the team.
    pub team_role: String,
    pub people: Vec<WorkspacePerson>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct OnlinePerson {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSize {
    pub id: String,
    pub name: String,
    #[ts(type = "number")]
    pub items: i64,
    /// Current contents, without earlier versions.
    #[ts(type = "number")]
    pub bytes: i64,
    #[ts(type = "number | null")]
    pub changed_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub version: String,
    /// Milliseconds the server has been running.
    #[ts(type = "number")]
    pub running_for: i64,
    #[ts(type = "number")]
    pub people: i64,
    #[ts(type = "number")]
    pub invited: i64,
    #[ts(type = "number")]
    pub turned_off: i64,
    pub online: Vec<OnlinePerson>,
    pub workspaces: Vec<WorkspaceSize>,
    /// Live API keys that stop working within seven days.
    #[ts(type = "number")]
    pub keys_expiring: i64,
}

//! Accounts, sessions, keys and the audit log, as the app and the command line read them.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// The greeting before there is a key. It carries no version, so a stranger cannot tell how old the
/// server is.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Hello {
    pub api: u32,
    /// The server's own ID, which stays when its address changes.
    pub server: String,
    pub sign_in: Vec<String>,
    /// The server can mail a link to whoever forgot their password.
    #[serde(default)]
    pub password_mail: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum ClientKind {
    #[default]
    App,
    Cli,
    Web,
}

/// Trades the code a browser brought back for a session.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
pub struct TokenRequest {
    pub code: String,
    /// The secret whose SHA-256 the sign-in page was opened with.
    pub verifier: String,
}

#[derive(Clone, Serialize, Deserialize, JsonSchema)]
pub struct Login {
    pub login: String,
    pub password: String,
    #[serde(default)]
    pub client: ClientKind,
    /// Machine name, shown in the list of sessions.
    #[serde(default)]
    pub name: String,
    /// Stay signed in.
    #[serde(default)]
    pub stay: bool,
    /// Two-factor code, when the account has it turned on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

#[derive(Clone, Serialize, Deserialize, JsonSchema)]
pub struct SignedIn {
    pub token: String,
    pub me: Me,
    pub server: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum AccountKind {
    Person,
    Service,
    Robot,
    Link,
    Guest,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct AccountInfo {
    pub id: String,
    pub kind: AccountKind,
    pub login: Option<String>,
    pub name: String,
    pub email: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct TeamInfo {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct RoleInfo {
    pub scope: String,
    pub place: String,
    pub root: String,
    pub role: String,
}

/// The key making the call.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CurrentKey {
    pub id: String,
    /// `session` or `key`.
    pub kind: String,
    pub name: String,
    pub limits: KeyLimits,
    /// Milliseconds since 1970.
    pub expires_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Me {
    pub account: AccountInfo,
    pub team: Option<TeamInfo>,
    pub roles: Vec<RoleInfo>,
    pub key: CurrentKey,
    /// Signing in also asks for a code from an authenticator app.
    #[serde(default)]
    pub two_factor: bool,
    /// Recovery codes not used yet.
    #[serde(default)]
    pub recovery_left: u32,
    /// The server's disk is running out of room.
    #[serde(default)]
    pub low_disk: bool,
}

impl Me {
    /// The one role that says what this person is on the server. Empty for a service account that
    /// only has roles on workspaces.
    pub fn role(&self) -> &str {
        if self.roles.iter().any(|one| one.scope == "server") {
            return "owner";
        }
        let team = self.roles.iter().find(|one| one.scope == "team");
        team.map_or("", |one| one.role.as_str())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub id: String,
    pub client: ClientKind,
    pub name: String,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub used_at: Option<i64>,
    pub used_ip: Option<String>,
    #[ts(type = "number | null")]
    pub expires_at: Option<i64>,
    pub current: bool,
}

/// What a key may do, intersected with its creator's rights at the time of the call. An unknown
/// field rejects the whole key: a limit an old server does not understand must not turn into no
/// limit.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(optional_fields)]
pub struct KeyLimits {
    /// `read`, `run`, `write` or `backup`. Empty means everything the creator can do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acts: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    /// May manage other keys of the same account.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub keys: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyInfo {
    pub id: String,
    pub name: String,
    pub account: String,
    pub account_name: String,
    /// The owner is a service account, whose keys the people looking after it may rotate.
    #[serde(default)]
    pub service: bool,
    /// Last four characters of the token.
    pub hint: String,
    pub limits: KeyLimits,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub used_at: Option<i64>,
    pub used_ip: Option<String>,
    #[ts(type = "number | null")]
    pub expires_at: Option<i64>,
    pub off: bool,
    #[ts(type = "number | null")]
    pub revoked_at: Option<i64>,
}

/// A token that stops working within the hour.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShortToken {
    pub token: String,
    /// Milliseconds since 1970.
    pub expires_at: i64,
}

/// An account for a pipeline: it has no password, only API keys, and belongs to the team rather
/// than to whoever made it.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct ServiceAccount {
    pub id: String,
    pub name: String,
    /// `developer` on the team, or `viewer`, `editor` or `admin` on one workspace.
    pub role: String,
    pub workspace: Option<String>,
    pub workspace_name: Option<String>,
    /// The one collection of that workspace the role is kept to.
    #[serde(default)]
    pub root: Option<String>,
    #[serde(default)]
    pub root_name: Option<String>,
    pub active: bool,
    #[ts(type = "number")]
    pub created_at: i64,
    /// Keys that still work.
    pub keys: u32,
    #[ts(type = "number | null")]
    pub used_at: Option<i64>,
}

#[derive(Clone, Serialize, Deserialize, JsonSchema, TS)]
pub struct NewKey {
    /// Shown only this once.
    pub token: String,
    pub key: KeyInfo,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuditLine {
    #[ts(type = "number")]
    pub seq: i64,
    #[ts(type = "number")]
    pub at: i64,
    pub team: Option<String>,
    pub actor: Option<String>,
    pub actor_name: Option<String>,
    pub credential: Option<String>,
    pub ip: Option<String>,
    pub act: String,
    pub place: String,
    pub allowed: bool,
    /// Number of refusals counted within one minute.
    #[ts(type = "number")]
    pub times: i64,
    pub detail: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceInfo {
    pub id: String,
    /// Empty when the viewer only has rights on a few items inside.
    pub name: Option<String>,
    pub team: String,
    pub kind: String,
    pub audience: String,
    pub team_role: String,
    /// What can be done on the whole workspace.
    pub can: Vec<String>,
    pub seq: i64,
    pub items: i64,
}

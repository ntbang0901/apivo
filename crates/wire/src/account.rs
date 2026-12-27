//! Tài khoản, phiên, khóa và nhật ký, như app và dòng lệnh đọc được.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Lời chào trước khi có khóa. Không có phiên bản, để người lạ không biết server cũ tới đâu.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Hello {
    pub api: u32,
    /// Mã riêng của server, không đổi khi đổi địa chỉ.
    pub server: String,
    pub sign_in: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ClientKind {
    #[default]
    App,
    Cli,
    Web,
}

#[derive(Clone, Serialize, Deserialize, JsonSchema)]
pub struct Login {
    pub login: String,
    pub password: String,
    #[serde(default)]
    pub client: ClientKind,
    /// Tên máy, hiện trong danh sách phiên.
    #[serde(default)]
    pub name: String,
    /// Giữ đăng nhập.
    #[serde(default)]
    pub stay: bool,
    /// Mã xác thực hai lớp, khi tài khoản có bật.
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

/// Khóa đang dùng để gọi.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CurrentKey {
    pub id: String,
    /// `session` hoặc `key`.
    pub kind: String,
    pub name: String,
    pub limits: KeyLimits,
    /// Mili giây từ 1970.
    pub expires_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Me {
    pub account: AccountInfo,
    pub team: Option<TeamInfo>,
    pub roles: Vec<RoleInfo>,
    pub key: CurrentKey,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub id: String,
    pub client: ClientKind,
    pub name: String,
    pub created_at: i64,
    pub used_at: Option<i64>,
    pub used_ip: Option<String>,
    pub expires_at: Option<i64>,
    pub current: bool,
}

/// Phần một khóa được làm, giao với quyền của người tạo lúc gọi. Trường lạ thì từ chối cả khóa: một
/// giới hạn mà server cũ không hiểu không được thành không giới hạn.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct KeyLimits {
    /// `read`, `run`, `write` hoặc `backup`. Trống là mọi việc người tạo làm được.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acts: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    /// Được quản lý khóa khác của cùng tài khoản.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keys: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct KeyInfo {
    pub id: String,
    pub name: String,
    pub account: String,
    pub account_name: String,
    /// Bốn ký tự cuối của token.
    pub hint: String,
    pub limits: KeyLimits,
    pub created_at: i64,
    pub used_at: Option<i64>,
    pub used_ip: Option<String>,
    pub expires_at: Option<i64>,
    pub off: bool,
    pub revoked_at: Option<i64>,
}

#[derive(Clone, Serialize, Deserialize, JsonSchema)]
pub struct NewKey {
    /// Chỉ hiện đúng lần này.
    pub token: String,
    pub key: KeyInfo,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AuditLine {
    pub seq: i64,
    pub at: i64,
    pub team: Option<String>,
    pub actor: Option<String>,
    pub actor_name: Option<String>,
    pub credential: Option<String>,
    pub ip: Option<String>,
    pub act: String,
    pub place: String,
    pub allowed: bool,
    /// Số lượt bị từ chối gom trong một phút.
    pub times: i64,
    pub detail: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceInfo {
    pub id: String,
    /// Trống khi người xem chỉ có quyền trên vài phần tử trong đó.
    pub name: Option<String>,
    pub team: String,
    pub kind: String,
    pub audience: String,
    pub team_role: String,
    /// Việc làm được trên cả workspace.
    pub can: Vec<String>,
    pub seq: i64,
    pub items: i64,
}

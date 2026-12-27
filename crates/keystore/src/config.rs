//! Cấu hình của từng loại kho, phần không bí mật.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    HashiCorp,
    Aws,
    OnePassword,
    Command,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::HashiCorp => "hashiCorp",
            Self::Aws => "aws",
            Self::OnePassword => "onePassword",
            Self::Command => "command",
        }
    }

    /// Chỗ trong kho là cả dòng chữ, không tách `?` hay `#`.
    pub fn takes_whole_line(self) -> bool {
        matches!(self, Self::OnePassword | Self::Command)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Config {
    HashiCorp(HashiCorp),
    Aws(AwsStore),
    OnePassword(OnePassword),
    Command(CommandStore),
}

impl Config {
    pub fn kind(&self) -> Kind {
        match self {
            Self::HashiCorp(_) => Kind::HashiCorp,
            Self::Aws(_) => Kind::Aws,
            Self::OnePassword(_) => Kind::OnePassword,
            Self::Command(_) => Kind::Command,
        }
    }

    /// Nơi nhận khóa đăng nhập. Đổi nơi này thì khóa cũ không được gửi theo.
    pub fn destination(&self) -> String {
        match self {
            Self::HashiCorp(vault) => vault.address.trim().trim_end_matches('/').to_owned(),
            Self::Aws(aws) => aws.endpoint.trim().trim_end_matches('/').to_owned(),
            Self::OnePassword(one) => one.account.trim().to_owned(),
            Self::Command(command) => command.line.clone(),
        }
    }

    /// Phải chạy chương trình trên máy, nên bị cấm khi app không được chạy lệnh.
    pub fn runs_programs(&self) -> bool {
        matches!(self, Self::OnePassword(_) | Self::Command(_))
    }

    /// Mỗi lượt lấy có thể hiện hộp xin phép của app khác, nên không dùng được khi không có ai.
    pub fn asks_on_screen(&self) -> bool {
        matches!(self, Self::OnePassword(one) if one.sign_in == OnePasswordSignIn::App)
    }
}

/// HashiCorp Vault, hoặc OpenBao vì cùng giao thức.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct HashiCorp {
    pub address: String,
    pub namespace: String,
    pub skip_verify: bool,
    pub auth: VaultAuth,
}

/// Ô để trống là dùng mặc định của Vault.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "method",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum VaultAuth {
    /// Đăng nhập trên trình duyệt bằng OIDC do chính Vault đặt.
    Oidc {
        #[serde(default)]
        mount: String,
        #[serde(default)]
        role: String,
        #[serde(default)]
        redirect: String,
    },
    /// Token gõ tay, hoặc đọc `~/.vault-token` lúc cần.
    Token {
        #[serde(default)]
        from_file: bool,
    },
    AppRole {
        #[serde(default)]
        mount: String,
        role_id: String,
    },
    /// userpass, LDAP, Okta.
    Password {
        engine: PasswordKind,
        #[serde(default)]
        mount: String,
        username: String,
    },
    /// ID token từ nhà cung cấp riêng, lấy bằng Authorization Code và PKCE.
    Jwt {
        issuer: String,
        client_id: String,
        #[serde(default)]
        scope: String,
        #[serde(default)]
        mount: String,
        #[serde(default)]
        role: String,
        #[serde(default)]
        redirect: String,
    },
}

impl Default for VaultAuth {
    fn default() -> Self {
        Self::Token { from_file: false }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PasswordKind {
    #[default]
    Userpass,
    Ldap,
    Okta,
}

impl PasswordKind {
    pub fn mount(self) -> &'static str {
        match self {
            Self::Userpass => "userpass",
            Self::Ldap => "ldap",
            Self::Okta => "okta",
        }
    }
}

/// AWS Secrets Manager và Parameter Store.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct AwsStore {
    pub region: String,
    pub keys: AwsKeySource,
    /// ARN hoặc số sê-ri của thiết bị MFA.
    pub mfa_serial: String,
    pub role_arn: String,
    /// Thay cho địa chỉ của AWS, ví dụ LocalStack hay VPC endpoint.
    pub endpoint: String,
}

/// Khóa AWS lấy từ đâu.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "source",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AwsKeySource {
    /// Một profile trong `~/.aws`, đọc lúc cần.
    Profile {
        #[serde(default)]
        profile: String,
    },
    /// Secret access key và session token nằm trong khóa đăng nhập của kết nối.
    Typed { access_key_id: String },
}

impl Default for AwsKeySource {
    fn default() -> Self {
        Self::Profile {
            profile: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct OnePassword {
    pub sign_in: OnePasswordSignIn,
    /// Địa chỉ hoặc ID tài khoản, khi máy có nhiều tài khoản.
    pub account: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum OnePasswordSignIn {
    /// App 1Password đang mở trên máy, nó tự hỏi vân tay.
    #[default]
    App,
    ServiceAccount,
}

/// Một lệnh do người dùng gõ, có chỗ `{name}`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CommandStore {
    pub line: String,
    /// Lệnh in JSON thì lấy trường này. Trống là lấy cả chữ in ra.
    pub field: String,
}

//! Configuration of each kind of store, the non-secret part.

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

    /// The location in the store is the whole text, without splitting on `?` or `#`.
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

    /// Where the credentials are sent. Changing it means the old credentials do not follow.
    pub fn destination(&self) -> String {
        match self {
            Self::HashiCorp(vault) => vault.address.trim().trim_end_matches('/').to_owned(),
            Self::Aws(aws) => aws.endpoint.trim().trim_end_matches('/').to_owned(),
            Self::OnePassword(one) => one.account.trim().to_owned(),
            Self::Command(command) => command.line.clone(),
        }
    }

    /// Needs to run a program on this machine, so it is blocked when the app may not run commands.
    pub fn runs_programs(&self) -> bool {
        matches!(self, Self::OnePassword(_) | Self::Command(_))
    }

    /// Each fetch may bring up another app's permission prompt, so it cannot be used when nobody is
    /// there.
    pub fn asks_on_screen(&self) -> bool {
        matches!(self, Self::OnePassword(one) if one.sign_in == OnePasswordSignIn::App)
    }
}

/// HashiCorp Vault, or OpenBao since it speaks the same protocol.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct HashiCorp {
    pub address: String,
    pub namespace: String,
    pub skip_verify: bool,
    pub auth: VaultAuth,
}

/// An empty box means Vault's default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "method",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum VaultAuth {
    /// Browser sign-in with OIDC set up by Vault itself.
    Oidc {
        #[serde(default)]
        mount: String,
        #[serde(default)]
        role: String,
        #[serde(default)]
        redirect: String,
    },
    /// A typed token, or `~/.vault-token` read when needed.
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
    /// An ID token from a separate provider, obtained with Authorization Code and PKCE.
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

/// AWS Secrets Manager and Parameter Store.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct AwsStore {
    pub region: String,
    pub keys: AwsKeySource,
    /// ARN or serial number of the MFA device.
    pub mfa_serial: String,
    pub role_arn: String,
    /// Replaces the AWS endpoint, for example LocalStack or a VPC endpoint.
    pub endpoint: String,
}

/// Where AWS keys come from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "source",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AwsKeySource {
    /// A profile in `~/.aws`, read when needed.
    Profile {
        #[serde(default)]
        profile: String,
    },
    /// The secret access key and session token are in the connection's credentials.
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
    /// Account URL or ID, when the machine has several accounts.
    pub account: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum OnePasswordSignIn {
    /// The 1Password app running on this machine; it asks for the fingerprint itself.
    #[default]
    App,
    ServiceAccount,
}

/// A command typed by the user, with a `{name}` placeholder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CommandStore {
    pub line: String,
    /// Take this field when the command prints JSON. Empty takes everything printed.
    pub field: String,
}

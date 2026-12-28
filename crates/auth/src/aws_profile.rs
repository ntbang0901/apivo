use std::{fmt, path::Path};

use crate::{
    AuthError,
    aws_files::{AwsFiles, Section},
    aws_sso::AwsSso,
};

/// AWS keys taken from a folder like `~/.aws`.
#[derive(Clone, PartialEq, Eq)]
pub struct AwsProfile {
    pub access_key: String,
    pub secret_key: String,
    pub session_token: Option<String>,
    pub region: Option<String>,
}

/// Masks the secret key and session token. The access key is not secret and tells which key is in use.
impl fmt::Debug for AwsProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AwsProfile")
            .field("access_key", &self.access_key)
            .field("secret_key", &"***")
            .field("session_token", &self.session_token.as_ref().map(|_| "***"))
            .field("region", &self.region)
            .finish()
    }
}

/// How a profile gets its keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AwsLogin {
    /// Keys written in the file.
    Keys(AwsProfile),
    /// Requires signing in to AWS IAM Identity Center and exchanging that for temporary keys.
    Sso(AwsSso),
}

/// One row for picking a profile. Carries no key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwsProfileInfo {
    pub name: String,
    pub region: Option<String>,
    pub needs_login: bool,
    /// Why this profile cannot be used.
    pub problem: Option<String>,
}

/// Ways of getting keys that need an external command or another service.
const UNSUPPORTED: [&str; 3] = [
    "credential_process",
    "web_identity_token_file",
    "login_session",
];

pub fn load_aws_profile(directory: &Path, profile: &str) -> Result<AwsLogin, AuthError> {
    let profile = match profile.trim() {
        "" => "default",
        name => name,
    };
    login(&AwsFiles::read(directory)?, profile)
}

pub fn list_aws_profiles(directory: &Path) -> Result<Vec<AwsProfileInfo>, AuthError> {
    let files = AwsFiles::read(directory)?;
    let info = |name: &str| {
        let login = login(&files, name);
        AwsProfileInfo {
            name: name.to_owned(),
            region: get(&files.profile(name), "region"),
            needs_login: matches!(login, Ok(AwsLogin::Sso(_))),
            problem: login.err().map(|error| error.to_string()),
        }
    };
    Ok(files.names().into_iter().map(info).collect())
}

fn login(files: &AwsFiles, profile: &str) -> Result<AwsLogin, AuthError> {
    let sections = files.profile(profile);
    if sections.is_empty() {
        return Err(AuthError::Invalid(format!(
            "there is no AWS profile \"{profile}\"; available: {}",
            files.names().join(", ")
        )));
    }
    let unsupported = |key: &str| {
        AuthError::Invalid(format!(
            "the AWS profile \"{profile}\" gets its keys through {key}, which is not supported yet"
        ))
    };
    // The AWS CLI prefers a role over static keys, so using those keys would silently have the wrong permissions.
    if get(&sections, "role_arn").is_some() {
        return Err(unsupported("role_arn"));
    }
    // The AWS CLI lets SSO win over static keys too.
    if let Some(sso) = AwsSso::read(files, profile, &sections)? {
        return Ok(AwsLogin::Sso(sso));
    }
    // Both keys must come from the same place, or keys of two accounts get mixed.
    let keys = sections.iter().find_map(|section| {
        let access_key = section.get("aws_access_key_id")?.to_string();
        let secret_key = section.get("aws_secret_access_key")?.to_string();
        Some((access_key, secret_key, section.get("aws_session_token")))
    });
    let Some((access_key, secret_key, session_token)) = keys else {
        let known = |key: &&str| get(&sections, key).is_some();
        return Err(match UNSUPPORTED.into_iter().find(known) {
            Some(key) => unsupported(key),
            None => AuthError::Invalid(format!(
                "the AWS profile \"{profile}\" is missing aws_access_key_id or aws_secret_access_key"
            )),
        });
    };
    Ok(AwsLogin::Keys(AwsProfile {
        access_key,
        secret_key,
        session_token: session_token.map(str::to_string),
        region: get(&sections, "region"),
    }))
}

pub(crate) fn get(sections: &[&Section], key: &str) -> Option<String> {
    let found = sections.iter().find_map(|section| section.get(key));
    found.map(str::to_string)
}

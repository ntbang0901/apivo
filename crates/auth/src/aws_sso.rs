//! Profiles that sign in through AWS IAM Identity Center (formerly AWS SSO).

use std::{fmt::Write, fs, path::Path};

use openssl::sha::sha1;
use serde_json::Value;

use crate::{
    AuthError,
    aws_files::{AwsFiles, Section},
    aws_profile::get,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwsSso {
    pub profile: String,
    /// Name of the `sso-session` section. `None` for a profile written the old way.
    pub session: Option<String>,
    pub start_url: String,
    /// Region of the sign-in portal, which may differ from the region requests are sent to.
    pub sso_region: String,
    pub account: String,
    pub role: String,
    /// Region requests are sent to.
    pub region: Option<String>,
    /// Address used instead of real AWS, the `endpoint_url` setting.
    pub endpoint: Option<String>,
}

impl AwsSso {
    /// `None` when the profile does not use SSO.
    pub(crate) fn read(
        files: &AwsFiles,
        profile: &str,
        sections: &[&Section],
    ) -> Result<Option<Self>, AuthError> {
        let own = |key: &str| get(sections, key);
        let session = own("sso_session");
        if session.is_none() && own("sso_start_url").is_none() {
            return Ok(None);
        }
        let shared = match &session {
            Some(name) => {
                let found = files.sessions.iter().find(|section| section.name == *name);
                Some(found.ok_or_else(|| {
                    AuthError::Invalid(format!(
                        "the AWS profile \"{profile}\" uses sso_session \"{name}\", but the config file has no [sso-session {name}] section"
                    ))
                })?)
            }
            None => None,
        };
        let need = |key: &str| {
            let value = shared
                .and_then(|section| section.get(key))
                .map(str::to_owned);
            value.or_else(|| own(key)).ok_or_else(|| {
                AuthError::Invalid(format!(
                    "the AWS profile \"{profile}\" uses SSO but has no {key}"
                ))
            })
        };
        Ok(Some(Self {
            profile: profile.to_owned(),
            start_url: need("sso_start_url")?,
            sso_region: need("sso_region")?,
            account: need("sso_account_id")?,
            role: need("sso_role_name")?,
            region: own("region"),
            endpoint: own("endpoint_url"),
            session,
        }))
    }

    /// The session the AWS CLI signed in to: the token and its ISO expiry. Read only: rotating the CLI's refresh
    /// token would break the CLI's session.
    pub fn cli_session(&self, directory: &Path) -> Option<(String, String)> {
        let name = self.session.as_deref().unwrap_or(&self.start_url);
        let mut file = String::new();
        for byte in sha1(name.as_bytes()) {
            let _ = write!(file, "{byte:02x}");
        }
        let path = directory.join("sso/cache").join(file + ".json");
        let saved: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        let text = |key: &str| saved.get(key)?.as_str().map(str::to_owned);
        let is_same = text("startUrl").is_none_or(|url| same(&url, &self.start_url));
        let found = (text("accessToken")?, text("expiresAt")?);
        is_same.then_some(found)
    }
}

fn same(one: &str, other: &str) -> bool {
    one.trim_end_matches(['/', '#']) == other.trim_end_matches(['/', '#'])
}

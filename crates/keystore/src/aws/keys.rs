//! How AWS keys get to a call: the connection's or the profile's key, then MFA, then the role.

use std::collections::HashMap;

use quick_xml::{Reader, events::Event};
use s1post_auth::{AwsLogin, load_aws_profile};
use serde_json::json;

use super::{Aws, Keys, hidden};
use crate::{
    AwsKeySource, SECRET_ACCESS_KEY, SESSION_TOKEN, Session, Status, Trouble, TroubleKind, now,
    wire::said,
};

/// A key that expires within this is requested again.
const MARGIN: i64 = 60_000;
/// `sts:GetSessionToken` allows at most 36 hours; 8 hours covers a working day.
const MFA_SECONDS: &str = "28800";
const ROLE_SECONDS: &str = "3600";

fn alive(session: &Session) -> bool {
    session.expires_at.is_none_or(|at| at > now() + MARGIN)
}

fn keys_of(session: &Session, region: Option<String>) -> Option<Keys> {
    Some(Keys {
        access_key: session.more["accessKeyId"].as_str()?.to_owned(),
        secret_key: session.more["secretAccessKey"].as_str()?.to_owned(),
        session_token: Some(session.token.clone()),
        region,
    })
}

fn kept(keys: &Keys, expires_at: Option<i64>) -> Session {
    Session {
        token: keys.session_token.clone().unwrap_or_default(),
        refresh: None,
        expires_at,
        renewable: false,
        more: json!({
            "accessKeyId": keys.access_key, "secretAccessKey": keys.secret_key,
            "region": keys.region,
        }),
    }
}

impl Aws<'_> {
    fn uses_mfa(&self) -> bool {
        !self.config.mfa_serial.trim().is_empty()
    }

    fn profile_region(&self) -> Option<String> {
        let AwsKeySource::Profile { profile } = &self.config.keys else {
            return None;
        };
        match load_aws_profile(self.keeper.aws.as_ref()?, profile).ok()? {
            AwsLogin::Keys(keys) => keys.region,
            AwsLogin::Sso(sso) => sso.region,
        }
    }

    /// The typed or profile key, before MFA and role.
    async fn base_keys(&self) -> Result<Keys, Trouble> {
        match &self.config.keys {
            AwsKeySource::Typed { access_key_id } => {
                let secret = self.store.credentials.get(SECRET_ACCESS_KEY);
                let (false, Some(secret)) = (access_key_id.trim().is_empty(), secret) else {
                    return Err(Trouble::other(
                        "enter the access key ID and secret access key",
                    ));
                };
                Ok(Keys {
                    access_key: access_key_id.trim().to_owned(),
                    secret_key: secret.to_owned(),
                    session_token: self.store.credentials.get(SESSION_TOKEN).map(str::to_owned),
                    region: None,
                })
            }
            AwsKeySource::Profile { profile } => {
                let directory = self
                    .keeper
                    .aws
                    .as_ref()
                    .ok_or_else(|| Trouble::other("the ~/.aws folder was not found"))?;
                let login = load_aws_profile(directory, profile)
                    .map_err(|error| Trouble::other(error.to_string()))?;
                match login {
                    AwsLogin::Keys(keys) => Ok(Keys {
                        access_key: keys.access_key,
                        secret_key: keys.secret_key,
                        session_token: keys.session_token,
                        region: keys.region,
                    }),
                    AwsLogin::Sso(sso) => self.sso_keys(&sso).await,
                }
            }
        }
    }

    /// The key that signs calls to the store.
    pub(super) async fn working(&self) -> Result<Keys, Trouble> {
        let gate = self.keeper.login_lock(&self.store.id);
        let _gate = gate.lock().await;
        let temporary = crate::keeper::lock(&self.keeper.temporary)
            .get(&self.store.id)
            .filter(|session| alive(session))
            .cloned();
        if let Some(session) = temporary {
            let region = session.more["region"].as_str().map(str::to_owned);
            if let Some(keys) = keys_of(&session, region) {
                return Ok(keys);
            }
        }
        let keys = if self.uses_mfa() {
            let session = self.keeper.session(self.store, self.sessions);
            let session = session.filter(|session| session.more["kind"] == "mfa" && alive(session));
            session
                .and_then(|session| keys_of(&session, self.profile_region()))
                .ok_or_else(|| {
                    Trouble::new(
                        TroubleKind::Code,
                        "enter the 6-digit code from the \
                    MFA device",
                    )
                })?
        } else {
            self.base_keys().await?
        };
        let role = self.config.role_arn.trim();
        if role.is_empty() {
            return Ok(keys);
        }
        let form = [
            ("Action", "AssumeRole"),
            ("RoleArn", role),
            ("RoleSessionName", s1post_core::APP_NAME),
            ("DurationSeconds", ROLE_SECONDS),
        ];
        let answer = self.sts(&keys, &form).await?;
        let (assumed, until) = credentials(&answer, keys.region.clone())?;
        crate::keeper::lock(&self.keeper.temporary)
            .insert(self.store.id.clone(), kept(&assumed, until));
        Ok(assumed)
    }

    /// Exchanges the long-term key and an MFA code for a temporary session, then keeps that
    /// session.
    pub(crate) async fn enter_code(&self, code: &str) -> Result<(), Trouble> {
        let code = code.trim();
        if code.len() != 6 || !code.chars().all(|digit| digit.is_ascii_digit()) {
            return Err(Trouble::new(
                TroubleKind::Code,
                "an MFA code is exactly 6 digits",
            ));
        }
        let keys = self.base_keys().await?;
        let form = [
            ("Action", "GetSessionToken"),
            ("DurationSeconds", MFA_SECONDS),
            ("SerialNumber", self.config.mfa_serial.trim()),
            ("TokenCode", code),
        ];
        let answer = self.sts(&keys, &form).await?;
        let (temporary, until) = credentials(&answer, keys.region)?;
        let mut session = kept(&temporary, until);
        session.more["kind"] = "mfa".into();
        self.keeper
            .keep_session(self.store, Some(session), self.sessions);
        Ok(())
    }

    /// Drops the temporary key being held. With `expired`, drops the MFA session too, so a new code
    /// is asked for.
    pub(super) fn drop_keys(&self, expired: bool) {
        crate::keeper::lock(&self.keeper.temporary).remove(&self.store.id);
        if expired && self.uses_mfa() {
            self.keeper.keep_session(self.store, None, self.sessions);
        }
    }

    /// One STS call. Returns the text of the tags in the XML answer.
    pub(super) async fn sts(
        &self,
        keys: &Keys,
        form: &[(&str, &str)],
    ) -> Result<HashMap<String, String>, Trouble> {
        let region = self.region(None, keys)?;
        let text = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(form)
            .append_pair("Version", "2011-06-15")
            .finish();
        let body = ("application/x-www-form-urlencoded; charset=utf-8", text);
        let ask = self.signed("sts", &region, keys, &[], body)?;
        let action = form.first().map_or("", |(_, value)| *value);
        let code = form.iter().find(|(name, _)| *name == "TokenCode");
        let mut hidden = hidden(keys);
        hidden.extend(code.map(|(_, value)| *value));
        let answer = self
            .wire
            .send(&format!("sts {action}"), ask, &hidden)
            .await?;
        let mut fields = xml(&answer.body);
        if answer.status >= 300 {
            if fields.contains_key("Code") {
                let message = fields.remove("Message").unwrap_or_default();
                if message.contains("MultiFactorAuthentication") {
                    return Err(Trouble::new(
                        TroubleKind::Code,
                        "AWS did not accept this MFA code. Wait for a new code and type it again",
                    ));
                }
                let mut trouble = self.refused(&answer, &region);
                if trouble.kind == TroubleKind::Other || action == "AssumeRole" {
                    trouble.message = format!("AWS refused {action}: {message}");
                }
                return Err(trouble);
            }
            let why = said(&answer).unwrap_or_default();
            return Err(Trouble::other(format!(
                "AWS returned status {} {why}",
                answer.status
            )));
        }
        Ok(fields)
    }

    pub(crate) fn status(&self) -> Status {
        if let AwsKeySource::Typed { .. } = self.config.keys
            && self.store.credentials.get(SECRET_ACCESS_KEY).is_none()
        {
            return Status::NoCredentials;
        }
        let session = self.keeper.session(self.store, self.sessions);
        if self.uses_mfa() {
            return match session.filter(|one| one.more["kind"] == "mfa" && alive(one)) {
                Some(session) => Status::Ready {
                    until: session.expires_at,
                },
                None => Status::SignedOut,
            };
        }
        let AwsKeySource::Profile { profile } = &self.config.keys else {
            return Status::Ready { until: None };
        };
        let Some(directory) = &self.keeper.aws else {
            return Status::NoCredentials;
        };
        match load_aws_profile(directory, profile) {
            Ok(AwsLogin::Keys(_)) => Status::Ready { until: None },
            Ok(AwsLogin::Sso(sso)) => self.sso_status(&sso, session),
            Err(_) => Status::NoCredentials,
        }
    }
}

fn credentials(
    fields: &HashMap<String, String>,
    region: Option<String>,
) -> Result<(Keys, Option<i64>), Trouble> {
    let get = |name: &str| {
        fields
            .get(name)
            .cloned()
            .ok_or_else(|| Trouble::other("the AWS response has no temporary credentials"))
    };
    let keys = Keys {
        access_key: get("AccessKeyId")?,
        secret_key: get("SecretAccessKey")?,
        session_token: Some(get("SessionToken")?),
        region,
    };
    let until = fields
        .get("Expiration")
        .and_then(|text| super::sso::time(text));
    Ok((keys, until))
}

/// The text of each leaf tag. No STS answer has two tags of the same name with different meanings.
pub(super) fn xml(body: &[u8]) -> HashMap<String, String> {
    let text = String::from_utf8_lossy(body);
    let mut reader = Reader::from_str(&text);
    let mut found = HashMap::new();
    let mut tag = String::new();
    while let Ok(event) = reader.read_event() {
        match event {
            Event::Start(start) => {
                tag = start.local_name().as_ref().to_owned();
            }
            Event::Text(content) => {
                let content = content.xml10_content();
                if !content.trim().is_empty() {
                    let entry: &mut String = found.entry(tag.clone()).or_default();
                    entry.push_str(content.trim());
                }
            }
            Event::End(_) => tag.clear(),
            Event::Eof => break,
            _ => {}
        }
    }
    found
}

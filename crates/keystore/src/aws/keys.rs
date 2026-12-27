//! Khóa AWS đi từ đâu tới lượt gọi: khóa của kết nối hay profile, rồi MFA, rồi role.

use std::collections::HashMap;

use quick_xml::{Reader, events::Event};
use s1post_auth::{AwsLogin, load_aws_profile};
use serde_json::json;

use super::{Aws, Keys, hidden};
use crate::{
    AwsKeySource, SECRET_ACCESS_KEY, SESSION_TOKEN, Session, Status, Trouble, TroubleKind, now,
    wire::said,
};

/// Khóa sắp hết hạn trong chừng này thì xin lại.
const MARGIN: i64 = 60_000;
/// `sts:GetSessionToken` cho tối đa 36 giờ, 8 giờ là đủ một ngày làm việc.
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

    /// Khóa gõ tay hoặc của profile, trước MFA và role.
    async fn base_keys(&self) -> Result<Keys, Trouble> {
        match &self.config.keys {
            AwsKeySource::Typed { access_key_id } => {
                let secret = self.store.credentials.get(SECRET_ACCESS_KEY);
                let (false, Some(secret)) = (access_key_id.trim().is_empty(), secret) else {
                    return Err(Trouble::other(
                        "chưa điền access key ID và secret access key",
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
                    .ok_or_else(|| Trouble::other("không tìm thấy thư mục ~/.aws"))?;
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

    /// Khóa để ký lượt gọi tới kho.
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
                .ok_or_else(|| Trouble::new(TroubleKind::Code, "cần mã 6 số của thiết bị MFA"))?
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

    /// Đổi khóa dài hạn cùng mã MFA lấy phiên tạm, rồi giữ phiên đó.
    pub(crate) async fn enter_code(&self, code: &str) -> Result<(), Trouble> {
        let code = code.trim();
        if code.len() != 6 || !code.chars().all(|digit| digit.is_ascii_digit()) {
            return Err(Trouble::new(TroubleKind::Code, "mã MFA gồm đúng 6 chữ số"));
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

    /// Bỏ khóa tạm đang giữ. `expired` thì bỏ cả phiên MFA, để hỏi mã mới.
    pub(super) fn drop_keys(&self, expired: bool) {
        crate::keeper::lock(&self.keeper.temporary).remove(&self.store.id);
        if expired && self.uses_mfa() {
            self.keeper.keep_session(self.store, None, self.sessions);
        }
    }

    /// Một lượt gọi STS. Trả về chữ của các thẻ trong câu trả lời XML.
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
                        "AWS không nhận mã MFA này. Đợi mã mới rồi gõ lại",
                    ));
                }
                let mut trouble = self.refused(&answer, &region);
                if trouble.kind == TroubleKind::Other || action == "AssumeRole" {
                    trouble.message = format!("AWS không cho {action}: {message}");
                }
                return Err(trouble);
            }
            let why = said(&answer).unwrap_or_default();
            return Err(Trouble::other(format!(
                "AWS trả mã {} {why}",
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
            .ok_or_else(|| Trouble::other("AWS trả lời thiếu khóa tạm"))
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

/// Chữ trong từng thẻ lá. Câu trả lời của STS không có hai thẻ cùng tên mang nghĩa khác nhau.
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

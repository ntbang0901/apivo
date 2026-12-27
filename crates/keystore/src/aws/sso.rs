//! Profile đăng nhập qua AWS IAM Identity Center.

use s1post_auth::AwsSso;
use s1post_core::{Request, Response};
use s1post_oauth::{AwsPortal, DeviceCode, OAuthError, Poll, Registration, Token};
use serde_json::json;

use super::{Aws, Keys};
use crate::{Device, Session, Status, Trouble, TroubleKind, now};

/// Lần đăng nhập bằng mã thiết bị đang chờ.
pub(crate) struct Pending {
    portal: AwsPortal,
    client: Registration,
    code: DeviceCode,
}

fn portal(sso: &AwsSso) -> AwsPortal {
    AwsPortal {
        start_url: sso.start_url.clone(),
        region: sso.sso_region.clone(),
        endpoint: sso.endpoint.clone(),
    }
}

fn failed(error: OAuthError) -> Trouble {
    match error {
        OAuthError::NeedsLogin => Trouble::sign_in(),
        other => Trouble::other(other.to_string()),
    }
}

/// `2027-01-15T08:00:00Z`, dạng AWS viết hạn dùng.
pub(super) fn time(text: &str) -> Option<i64> {
    let (date, clock) = text.trim().split_once('T')?;
    let clock = clock
        .strip_suffix('Z')
        .or_else(|| clock.strip_suffix("+00:00"))?;
    let number = |part: Option<&str>| part?.parse::<i64>().ok();
    let mut date = date.split('-');
    let (year, month, day) = (
        number(date.next())?,
        number(date.next())?,
        number(date.next())?,
    );
    let mut clock = clock.split(':');
    let (hour, minute) = (number(clock.next())?, number(clock.next())?);
    let second = number(clock.next()?.split('.').next())?;
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Năm bắt đầu từ tháng 3 để ngày nhuận nằm cuối năm.
    let (y, m) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day - 1 - 719_468;
    Some((days * 86_400 + hour * 3600 + minute * 60 + second) * 1000)
}

impl Aws<'_> {
    async fn ask(
        &self,
        what: &str,
        request: Request,
        hidden: &[&str],
    ) -> Result<Response, Trouble> {
        self.wire.send(what, request, hidden).await
    }

    /// Phiên của AWS CLI còn hạn thì dùng. App chỉ đọc: đổi refresh token của CLI thì phiên của CLI hỏng.
    fn cli_session(&self, sso: &AwsSso) -> Option<String> {
        let (token, until) = sso.cli_session(self.keeper.aws.as_ref()?)?;
        (time(&until)? > now() + 60_000).then_some(token)
    }

    async fn portal_token(&self, sso: &AwsSso) -> Result<String, Trouble> {
        if let Some(token) = self.cli_session(sso) {
            return Ok(token);
        }
        let session = self
            .keeper
            .session(self.store, self.sessions)
            .filter(|session| session.more["kind"] == "sso")
            .ok_or_else(Trouble::sign_in)?;
        if session.expires_at.is_none_or(|at| at > now() + 60_000) {
            return Ok(session.token);
        }
        let registration: Registration =
            serde_json::from_value(session.more["registration"].clone())
                .map_err(|_| Trouble::sign_in())?;
        let old = Token {
            refresh: session.refresh.clone(),
            registration: Some(Box::new(registration.clone())),
            ..Token::default()
        };
        let request = portal(sso).refresh_request(&old).map_err(failed)?;
        let hidden = [registration.secret.as_str()];
        let answer = self.ask("sso làm mới phiên", request, &hidden).await?;
        let new = Token::read_aws(&answer, now()).map_err(|_| Trouble::sign_in())?;
        let token = new.access.clone();
        self.keep(
            Token {
                refresh: new.refresh.clone().or(session.refresh),
                ..new
            },
            &registration,
        );
        Ok(token)
    }

    fn keep(&self, token: Token, registration: &Registration) {
        let session = Session {
            token: token.access,
            refresh: token.refresh,
            expires_at: token.expires_at,
            renewable: false,
            more: json!({ "kind": "sso", "registration": registration }),
        };
        self.keeper
            .keep_session(self.store, Some(session), self.sessions);
    }

    /// Khóa tạm của role trong profile.
    pub(super) async fn sso_keys(&self, sso: &AwsSso) -> Result<Keys, Trouble> {
        let token = self.portal_token(sso).await?;
        let request = portal(sso)
            .keys_request(&sso.account, &sso.role, &token)
            .map_err(failed)?;
        let what = format!("sso lấy khóa của role {}", sso.role);
        let answer = self.ask(&what, request, &[&token]).await?;
        let keys = s1post_oauth::AwsKeys::read(&answer).map_err(|error| {
            if error == OAuthError::NeedsLogin {
                self.keeper.keep_session(self.store, None, self.sessions);
            }
            failed(error)
        })?;
        let keys_ = Keys {
            access_key: keys.access_key,
            secret_key: keys.secret_key,
            session_token: Some(keys.session_token),
            region: sso.region.clone(),
        };
        // Khóa của role sống cả giờ, không phải xin lại cho từng secret.
        if self.config.role_arn.trim().is_empty() && self.config.mfa_serial.trim().is_empty() {
            let kept = Session {
                token: keys_.session_token.clone().unwrap_or_default(),
                expires_at: Some(keys.expires_at),
                more: json!({
                    "accessKeyId": keys_.access_key, "secretAccessKey": keys_.secret_key,
                    "region": keys_.region,
                }),
                ..Session::default()
            };
            crate::keeper::lock(&self.keeper.temporary).insert(self.store.id.clone(), kept);
        }
        Ok(keys_)
    }

    pub(super) fn sso_status(&self, sso: &AwsSso, session: Option<Session>) -> Status {
        let usable = session.filter(|session| {
            session.more["kind"] == "sso"
                && (session.refresh.is_some()
                    || session.expires_at.is_none_or(|at| at > now() + 60_000))
        });
        if self.cli_session(sso).is_some() {
            return Status::Ready { until: None };
        }
        match usable {
            Some(session) => Status::Ready {
                until: session.expires_at.filter(|_| session.refresh.is_none()),
            },
            None => Status::SignedOut,
        }
    }

    pub(crate) async fn begin_device(&self) -> Result<Device, Trouble> {
        let crate::AwsKeySource::Profile { profile } = &self.config.keys else {
            return Err(Trouble::other("kết nối này không dùng profile SSO"));
        };
        let directory = self
            .keeper
            .aws
            .as_ref()
            .ok_or_else(|| Trouble::other("không tìm thấy thư mục ~/.aws"))?;
        let login = s1post_auth::load_aws_profile(directory, profile)
            .map_err(|error| Trouble::other(error.to_string()))?;
        let s1post_auth::AwsLogin::Sso(sso) = login else {
            return Err(Trouble::other("profile này không đăng nhập bằng SSO"));
        };
        let portal = portal(&sso);
        let request = portal.register_request().map_err(failed)?;
        let answer = self.ask("sso đăng ký máy này", request, &[]).await?;
        let client = Registration::read(&answer).map_err(failed)?;
        let request = portal.device_request(&client).map_err(failed)?;
        let hidden = [client.secret.as_str()];
        let answer = self.ask("sso xin mã đăng nhập", request, &hidden).await?;
        let code = DeviceCode::read_aws(&answer, now()).map_err(failed)?;
        Ok(Device {
            url: code
                .filled_page
                .clone()
                .unwrap_or_else(|| code.page.clone()),
            code: code.user_code.clone(),
            until: code.expires_at.unwrap_or_else(|| now() + 600_000),
            interval: code.interval,
            pending: Pending {
                portal,
                client,
                code,
            },
        })
    }

    pub(crate) async fn poll_device(&self, device: &Device) -> Result<Option<u64>, Trouble> {
        let Pending {
            portal,
            client,
            code,
        } = &device.pending;
        let request = portal.poll_request(client, code).map_err(failed)?;
        let hidden = [client.secret.as_str(), code.device_code.as_str()];
        let answer = self
            .ask("sso hỏi kết quả đăng nhập", request, &hidden)
            .await?;
        let poll = DeviceCode::poll_aws(&answer, client, device.interval, now())
            .map_err(|error| Trouble::new(TroubleKind::Denied, error.to_string()))?;
        Ok(match poll {
            Poll::Wait(seconds) => Some(seconds),
            Poll::Done(token) => {
                self.keep(token, client);
                None
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_time_aws_writes() {
        assert_eq!(time("2027-01-15T08:00:00Z"), Some(1_800_000_000_000));
        assert_eq!(time("2024-02-29T00:00:00.5+00:00"), Some(1_709_164_800_000));
        assert_eq!(time("mai"), None);
    }
}

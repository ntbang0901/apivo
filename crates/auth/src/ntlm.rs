use std::time::{SystemTime, UNIX_EPOCH};

use s1post_core::{Auth, Request, Response};

use crate::{
    AuthError, SignContext, Verdict,
    challenge::challenges,
    crypto::{base64, base64_lenient},
    ntlm_message::{Identity, ServerChallenge, authenticate, negotiate, upper},
    params::{filled, required},
    simple::set_authorization,
};

/// Ba lượt gửi của NTLM trên cùng một kết nối: gửi trần, xin challenge, rồi trả lời.
#[derive(Default)]
pub enum Handshake {
    #[default]
    Start,
    Negotiate,
    Authenticate(ServerChallenge),
}

impl Handshake {
    pub fn sign(
        &mut self,
        auth: &Auth,
        request: &mut Request,
        context: &SignContext<'_>,
    ) -> Result<(), AuthError> {
        let identity = identity(auth)?;
        let message = match self {
            // Header Authorization người dùng tự đặt sẽ làm server không đưa challenge.
            Self::Start => {
                request.headers.remove("Authorization");
                return Ok(());
            }
            Self::Negotiate => negotiate(&identity),
            Self::Authenticate(challenge) => {
                let mut client_nonce = [0; 8];
                for (to, from) in client_nonce.iter_mut().zip((context.nonce)(8).bytes()) {
                    *to = from;
                }
                authenticate(&identity, challenge, file_time(context.now), &client_nonce)?
            }
        };
        set_authorization(request, format!("NTLM {}", base64(message)));
        Ok(())
    }

    pub fn review(&mut self, auth: &Auth, response: &Response) -> Result<Verdict, AuthError> {
        let found = challenges(response);
        let Some(challenge) = found.iter().find(|challenge| challenge.scheme == "ntlm") else {
            return Ok(Verdict::Done);
        };
        if identity(auth).is_err() {
            return Ok(Verdict::Done);
        }
        *self = match (&self, &challenge.token) {
            (Self::Start, _) => Self::Negotiate,
            (Self::Negotiate, Some(token)) => {
                Self::Authenticate(ServerChallenge::parse(&base64_lenient(token))?)
            }
            // Bị từ chối sau khi đã trả lời là sai tên hoặc mật khẩu.
            _ => return Ok(Verdict::Done),
        };
        Ok(Verdict::Resend)
    }
}

/// Khi ô domain trống, domain lấy từ `DOMAIN\user` hoặc `user@domain`.
fn identity(auth: &Auth) -> Result<Identity, AuthError> {
    let mut username = required(auth, "username", "username")?;
    let mut domain = filled(auth, "domain").unwrap_or_default();
    if domain.is_empty() {
        if let Some((before, after)) = username.split_once('\\') {
            (domain, username) = (before.to_string(), after.to_string());
        } else if let Some((before, after)) = username.rsplit_once('@') {
            (username, domain) = (before.to_string(), after.to_string());
        }
    }
    Ok(Identity {
        username,
        password: filled(auth, "password").unwrap_or_default(),
        domain: upper(&domain),
        workstation: upper(&filled(auth, "workstation").unwrap_or_default()),
    })
}

/// Số khoảng 100 nano giây từ năm 1601, cách Windows ghi thời gian.
fn file_time(now: SystemTime) -> u64 {
    const FROM_1601_TO_1970: u64 = 116_444_736_000_000_000;
    let since = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    FROM_1601_TO_1970 + (since.as_nanos() / 100) as u64
}

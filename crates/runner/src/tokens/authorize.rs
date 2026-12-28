//! Điền token vào phần xác thực trước khi ký.

use std::{pin::Pin, sync::Arc};

use s1post_core::{Auth, Scopes};
use s1post_http::SendOptions;
use s1post_oauth::{Config, KIND as OAUTH2, Token};

use super::{
    Desk, TokenError, TokenInfo, Want,
    aws::KIND as AWS_V4,
    desk::{is_enough, login_needed},
    login_request::{KIND as LOGIN_REQUEST, LoginRequest},
    moment::now,
    params::usable_paste,
};
use crate::{
    event::ItemOutcome,
    item::{Finished, Turn},
    plan::{ItemInfo, Step},
    saved::Errand,
    session::Session,
    vault::LoginSecrets,
};

/// Xác thực đã có đủ giá trị để ký.
pub(crate) struct Authorized {
    /// `None` khi request này không cần xác thực.
    pub auth: Option<Auth>,
    /// Có khi token xin lại được, để dùng nếu server trả 401.
    pub lease: Option<Lease>,
}

/// Token vừa gắn vào request và cách lấy cái khác.
pub(crate) struct Lease {
    pub auth: Auth,
    sent: String,
    /// Token dán sẵn. Cách xin token nằm cạnh nó chưa được kiểm, nên có thể còn thiếu giá trị.
    pub pasted: bool,
}

/// Request đang cần token.
pub(crate) struct Caller<'a> {
    pub item: &'a Arc<ItemInfo>,
    pub turn: &'a Turn,
    pub options: &'a SendOptions,
    /// Xác thực nhận từ cấp cha chứ không phải của riêng request.
    pub inherits: bool,
    pub secrets: &'a LoginSecrets,
}

impl Session {
    fn desk(&self, caller: &Caller<'_>) -> Desk {
        Desk::new(
            &self.tools,
            caller.options.clone(),
            self.listener.clone(),
            caller.item.clone(),
            self.released.clone(),
            caller.secrets.items.clone(),
        )
    }

    /// Kiểu không dùng token thì trả lại y nguyên.
    pub async fn authorize(
        self: &Arc<Self>,
        auth: Option<Auth>,
        caller: Caller<'_>,
        scopes: &mut Scopes,
    ) -> Result<Authorized, TokenError> {
        let plain = |auth| Ok(Authorized { auth, lease: None });
        let Some(auth) = auth else { return plain(None) };
        match auth.kind.as_str() {
            OAUTH2 => {
                let config = Config::read(&auth).map_err(TokenError::failed)?;
                let Some(config) = config else {
                    return plain(Some(auth));
                };
                match usable_paste(&auth) {
                    // Token dán sẵn hay đi theo collection nhập vào, và thường đã chết từ lâu.
                    Some(sent) => Ok(Authorized {
                        lease: (config.auto_refresh && config.retry_on_401).then(|| Lease {
                            auth: auth.clone(),
                            sent,
                            pasted: true,
                        }),
                        auth: Some(auth),
                    }),
                    None => {
                        self.with_oauth_boxed(auth, &config, Want::Usable, &caller)
                            .await
                    }
                }
            }
            LOGIN_REQUEST => {
                let login = LoginRequest::read(&auth).map_err(TokenError::failed)?;
                if login.request == caller.item.id {
                    // Collection đặt xác thực chung bằng request đăng nhập nằm ngay trong nó: chính request
                    // đó thì gửi không kèm token.
                    return if caller.inherits {
                        plain(None)
                    } else {
                        Err(TokenError::failed(
                            "request đăng nhập không thể lấy token từ chính nó. Hãy đổi xác thực của nó",
                        ))
                    };
                }
                self.with_login(auth, &login, Want::Usable, &caller, scopes)
                    .await
            }
            AWS_V4 => {
                let desk = self.desk(&caller);
                let Some(profile) = desk.aws_profile(&auth) else {
                    return plain(Some(auth));
                };
                plain(self.with_aws_boxed(&desk, auth, &profile, &caller).await?)
            }
            _ => plain(Some(auth)),
        }
    }

    async fn with_aws(
        &self,
        desk: &Desk,
        auth: Auth,
        profile: &str,
        caller: &Caller<'_>,
    ) -> Result<Option<Auth>, TokenError> {
        let filled = desk.with_aws(auth, profile, self.preview).await;
        if !self.preview {
            return filled.map_err(|error| match (error, self.tools.config.login_hint) {
                (TokenError::LoginNeeded(why), Some(_)) => TokenError::LoginNeeded(format!(
                    "{why}. Chạy `aws sso login --profile {profile}` rồi thử lại"
                )),
                (error, _) => error,
            });
        }
        // Bản xem trước thì cứ hiện request chưa ký, kèm lý do.
        Ok(filled.unwrap_or_else(|error| {
            self.warn(caller.item, error.to_string());
            None
        }))
    }

    /// Lấy token khác sau khi server từ chối token vừa gửi.
    pub async fn renew(
        self: &Arc<Self>,
        lease: Lease,
        caller: Caller<'_>,
        scopes: &mut Scopes,
    ) -> Result<Authorized, TokenError> {
        let Lease { auth, sent, .. } = lease;
        let want = Want::OtherThan(sent);
        if auth.kind == LOGIN_REQUEST {
            let login = LoginRequest::read(&auth).map_err(TokenError::failed)?;
            return self.with_login(auth, &login, want, &caller, scopes).await;
        }
        let config = Config::read(&auth).map_err(TokenError::failed)?;
        let config = config.ok_or_else(|| TokenError::failed("chưa có cách lấy token"))?;
        self.with_oauth_boxed(auth, &config, want, &caller).await
    }

    async fn with_oauth(
        &self,
        auth: Auth,
        config: &Config,
        want: Want,
        caller: &Caller<'_>,
    ) -> Result<Authorized, TokenError> {
        if self.preview {
            let saved = self.tools.config.tokens.load(&TokenInfo::of(config).key)?;
            let saved = saved.filter(|token| is_enough(config, &want, token));
            if saved.is_none() {
                self.warn(
                    caller.item,
                    if config.grant.needs_person() {
                        login_needed(config).to_string()
                    } else {
                        "chưa có token, app sẽ tự lấy khi gửi".to_owned()
                    },
                );
            }
            let value = saved
                .as_ref()
                .and_then(|token| token.value(config.uses_id_token));
            return Ok(Authorized {
                auth: value.map(|value| auth.with("accessToken", value)),
                lease: None,
            });
        }
        self.listener.reveal(crate::event::Reveal::Login(&auth));
        // Logging in through the browser is waiting for the user.
        let _hold = config.grant.needs_person().then(|| self.scripts.hold());
        let token = self
            .desk(caller)
            .obtain(config, want)
            .await
            .map_err(|error| self.with_hint(error))?;
        let value = token.value(config.uses_id_token).ok_or_else(|| {
            TokenError::failed(if config.uses_id_token {
                "nhà cung cấp không trả ID token. Thêm openid vào scope rồi lấy token lại, hoặc đổi sang gửi access token"
            } else {
                "nhà cung cấp chỉ trả ID token, không có access token. Đổi sang gửi ID token"
            })
        })?;
        let can_renew = config.auto_refresh && config.retry_on_401;
        let can_renew = can_renew && (token.refresh.is_some() || !config.grant.needs_person());
        let lease = can_renew.then(|| Lease {
            auth: auth.clone(),
            sent: value.to_owned(),
            pasted: false,
        });
        let mut filled = auth.with("accessToken", value);
        if let Some(kind) = &token.kind {
            filled = filled.with("tokenType", kind.as_str());
        }
        Ok(Authorized {
            auth: Some(filled),
            lease,
        })
    }

    fn with_hint(&self, error: TokenError) -> TokenError {
        match (error, self.tools.config.login_hint) {
            (TokenError::LoginNeeded(why), Some(hint)) => {
                TokenError::LoginNeeded(format!("{why}. {hint}"))
            }
            (error, _) => error,
        }
    }

    async fn with_login(
        self: &Arc<Self>,
        auth: Auth,
        login: &LoginRequest,
        want: Want,
        caller: &Caller<'_>,
        scopes: &mut Scopes,
    ) -> Result<Authorized, TokenError> {
        let step = self.steps.iter().find(|step| step.info.id == login.request);
        let name = step.map_or("request đăng nhập", |step| &*step.info.name);
        let info = login.info(name, &scopes.environment);
        let is_enough = |token: &Token| match &want {
            Want::OtherThan(refused) => token.access != *refused,
            Want::Usable => token.is_fresh(false, now()),
        };
        let tokens = &self.tools.config.tokens;
        if self.preview {
            let saved = tokens.load(&info.key)?.filter(is_enough);
            if saved.is_none() {
                self.warn(
                    caller.item,
                    "chưa có token, app sẽ chạy request đăng nhập khi gửi".to_owned(),
                );
            }
            return Ok(Authorized {
                auth: saved.map(|token| login.apply(&token.access)),
                lease: None,
            });
        }
        let is_waiting = caller.turn.errand.waiting.contains(&login.request);
        if is_waiting || self.logs_in_circles(&login.request) {
            return Err(TokenError::failed(format!(
                "\"{name}\" lại cần chính nó để đăng nhập nên chạy mãi không xong. Hãy đổi xác thực của nó"
            )));
        }
        let ready = tokens.load(&info.key)?.filter(is_enough);
        let token = match ready {
            Some(token) => token,
            None => {
                let mut errand = caller.turn.errand.clone();
                errand.logins.push(info.key.clone());
                tokens
                    .once(&info, &caller.turn.errand.logins, is_enough, |_| {
                        self.log_in(step, login, name, errand, caller, scopes)
                    })
                    .await?
            }
        };
        let lease = (!auth.flag("disableRetryRequest")).then(|| Lease {
            auth,
            sent: token.access.clone(),
            pasted: false,
        });
        Ok(Authorized {
            auth: Some(login.apply(&token.access)),
            lease,
        })
    }

    /// Đi theo các request đăng nhập bắt đầu từ `first` có quay lại chỗ cũ không. Phải biết trước khi giữ
    /// khóa của token nào: hai luồng đi vào vòng đó từ hai đầu thì chờ nhau mãi.
    fn logs_in_circles(&self, first: &str) -> bool {
        let mut seen = vec![first.to_owned()];
        loop {
            let step = self
                .steps
                .iter()
                .find(|step| seen.last() == Some(&step.info.id));
            let Some(step) = step else { return false };
            let own = step.request.auth.as_ref();
            let auth = own.or(step.inherited_auth.as_ref());
            let auth = auth.filter(|auth| auth.kind == LOGIN_REQUEST);
            let Some(Ok(next)) = auth.map(LoginRequest::read) else {
                return false;
            };
            // Nhận xác thực chung trỏ vào chính nó thì gửi không kèm token.
            if own.is_none() && next.request == step.info.id {
                return false;
            }
            if seen.contains(&next.request) {
                return true;
            }
            seen.push(next.request);
        }
    }

    async fn log_in(
        self: &Arc<Self>,
        step: Option<&Step>,
        login: &LoginRequest,
        name: &str,
        errand: Errand,
        caller: &Caller<'_>,
        scopes: &mut Scopes,
    ) -> Result<Token, TokenError> {
        let who = step.map_or("request đăng nhập".to_owned(), |_| {
            format!("request đăng nhập \"{name}\"")
        });
        let because =
            |reason: String| TokenError::failed(format!("{who} không dùng được: {reason}"));
        caller.turn.errand.may_grow().map_err(because)?;
        let outcome = match step {
            Some(step) => {
                let mut turn = caller.turn.inside(&step.info);
                turn.errand = Errand {
                    for_token: true,
                    ..errand.with(&step.info.id)
                };
                let finished = self.perform_boxed(step, turn, scopes.clone()).await;
                // Script của request đăng nhập hay cất thêm biến, nên giữ lại như khi gửi nó bằng tay.
                let local = std::mem::take(&mut scopes.local);
                *scopes = Scopes {
                    local,
                    ..finished.scopes
                };
                finished.report.outcome
            }
            None => {
                let saved = self.saved_requests.as_ref();
                let saved = saved.ok_or_else(|| {
                    because("không có request này trong collection đang chạy".into())
                })?;
                let errand = Errand {
                    for_token: true,
                    clock: Some(self.scripts.clock()),
                    ..errand
                };
                let sent = saved.send(&login.request, errand).await;
                sent.map_err(because)?.outcome.clone()
            }
        };
        match outcome {
            ItemOutcome::Answered(exchange) => login.extract(&exchange).map_err(because),
            ItemOutcome::Failed(error) => Err(because(error.error.to_string())),
            ItemOutcome::NotSent(reason) => Err(because(reason)),
            ItemOutcome::Skipped | ItemOutcome::Preview { .. } => {
                Err(because("script của nó đã bỏ qua lần gửi".into()))
            }
            ItemOutcome::Called(_) => Err(because("đây không phải một request HTTP".into())),
        }
    }

    /// Đóng hộp ở hàm riêng: để trong `authorize` thì tầng nào của chuỗi đăng nhập cũng giữ chỗ trên
    /// ngăn xếp cho phần xin token này, dù nó chỉ chạy ở tầng cuối.
    fn with_oauth_boxed<'a>(
        &'a self,
        auth: Auth,
        config: &'a Config,
        want: Want,
        caller: &'a Caller<'_>,
    ) -> Pin<Box<dyn Future<Output = Result<Authorized, TokenError>> + Send + 'a>> {
        Box::pin(self.with_oauth(auth, config, want, caller))
    }

    /// Như [`Self::with_oauth_boxed`].
    fn with_aws_boxed<'a>(
        &'a self,
        desk: &'a Desk,
        auth: Auth,
        profile: &'a str,
        caller: &'a Caller<'_>,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Auth>, TokenError>> + Send + 'a>> {
        Box::pin(self.with_aws(desk, auth, profile, caller))
    }

    /// Chạy request bên trong một request khác. Kiểu trả về ghi rõ để trình biên dịch gỡ được vòng gọi lại.
    fn perform_boxed<'a>(
        self: &'a Arc<Self>,
        step: &'a Step,
        turn: Turn,
        scopes: Scopes,
    ) -> Pin<Box<dyn Future<Output = Finished> + Send + 'a>> {
        Box::pin(self.perform(step, turn, scopes))
    }
}

use std::{sync::Arc, time::Duration};

use s1post_auth::AwsSso;
use s1post_core::Auth;
use s1post_local::now;
use s1post_oauth::{AwsPortal, Config, DeviceCode, OAuthError, Poll, Registration};
use s1post_runner::{Desk, Listener, Reveal, TokenError, TokenInfo};
use tokio::{sync::Notify, time::sleep};

use super::{Attempt, LoginState, LoginStep, LoginView, quiet_polls::QuietPolls, refused};
use crate::ApiError;

/// When the server does not say how long the code lives. Milliseconds.
const USUAL_LIFE: i64 = 15 * 60 * 1000;
/// A short network drop should not make the user start over.
const MOST_BREAKS: u32 = 3;

/// The code awaiting confirmation, and how to ask the server whether it is done.
pub(super) struct Ask {
    code: DeviceCode,
    from: From,
}

enum From {
    OAuth(Box<Config>),
    Aws(AwsPortal, Registration),
}

impl Ask {
    pub async fn oauth(desk: &Desk, config: Box<Config>) -> Result<Self, ApiError> {
        let invalid = |error: OAuthError| ApiError::refused(error.to_string());
        let request = config.device_request().map_err(invalid)?;
        let exchange = desk.send(request, &[]).await.map_err(refused)?;
        Ok(Self {
            code: DeviceCode::read(exchange.response(), now()).map_err(invalid)?,
            from: From::OAuth(config),
        })
    }

    pub async fn aws(desk: &Desk, sso: &AwsSso) -> Result<Self, ApiError> {
        let portal = TokenInfo::of_aws(sso).portal;
        let portal =
            portal.ok_or_else(|| ApiError::internal("the AWS sign-in portal is missing"))?;
        let (client, code) = desk.aws_device(&portal).await.map_err(refused)?;
        Ok(Self {
            code,
            from: From::Aws(portal, client),
        })
    }

    /// The outer error means the server could not be reached, the inner one that it refused.
    async fn again(
        &self,
        desk: &Desk,
        interval: u64,
    ) -> Result<Result<Poll, OAuthError>, TokenError> {
        let config = match &self.from {
            From::Aws(portal, client) => {
                return desk.aws_poll(portal, client, &self.code, interval).await;
            }
            From::OAuth(config) => config,
        };
        let request = match config.poll_request(&self.code) {
            Ok(request) => request,
            Err(error) => return Ok(Err(error)),
        };
        let exchange = desk.send(request, &[&self.code.device_code]).await?;
        Ok(DeviceCode::poll(exchange.response(), interval, now()))
    }
}

impl Attempt {
    pub(super) async fn device(self, ask: Ask, stop: Arc<Notify>) -> Result<LoginView, ApiError> {
        let code = &ask.code;
        let hidden = Auth::new("bearer").with("token", code.device_code.as_str());
        self.prepared.recorder.reveal(Reveal::Login(&hidden));
        let until = code.expires_at.unwrap_or_else(|| now() + USUAL_LIFE);
        let view = LoginView {
            step: Some(LoginStep::Device {
                code: code.user_code.clone(),
                page: code.page.clone(),
                filled_page: code.filled_page.clone(),
            }),
            until: Some(until),
            ..LoginView::new(&self.id, LoginState::Waiting)
        };
        let life = Duration::from_millis(until.saturating_sub(now()).max(0).unsigned_abs());
        tokio::spawn(async move {
            let last = tokio::select! {
                last = self.poll(&ask) => last.unwrap_or_else(|reason| self.failed(reason)),
                () = stop.notified() => LoginView::new(&self.id, LoginState::Cancelled),
                () = sleep(life) => self.failed("the code expired before the sign-in finished. Get a new code"),
            };
            self.finish(last);
        });
        Ok(view)
    }

    async fn poll(&self, ask: &Ask) -> Result<LoginView, String> {
        let quiet = Arc::new(QuietPolls(self.prepared.recorder.clone()));
        let desk = self.prepared.desk.heard_by(quiet);
        let mut interval = ask.code.interval;
        let mut breaks = 0;
        loop {
            sleep(Duration::from_secs(interval)).await;
            let answer = match ask.again(&desk, interval).await {
                Ok(answer) => answer,
                Err(_) if breaks < MOST_BREAKS => {
                    breaks += 1;
                    continue;
                }
                Err(error) => return Err(error.to_string()),
            };
            breaks = 0;
            match answer.map_err(|error| error.to_string())? {
                Poll::Done(token) => return self.done(&token).map_err(|error| error.message),
                Poll::Wait(next) => interval = next,
            }
        }
    }
}

use std::{sync::Arc, time::Duration};

use s1post_core::Auth;
use s1post_local::now;
use s1post_oauth::{DeviceCode, Poll};
use s1post_runner::{Listener, Reveal};
use tokio::{sync::Notify, time::sleep};

use super::{Attempt, LoginState, LoginStep, LoginView, quiet_polls::QuietPolls, refused};
use crate::ApiError;

/// Khi server không nói mã sống bao lâu. Mili giây.
const USUAL_LIFE: i64 = 15 * 60 * 1000;
/// Rớt mạng một lúc thì chưa nên bắt người dùng làm lại từ đầu.
const MOST_BREAKS: u32 = 3;

impl Attempt {
    pub(super) async fn device(self, stop: Arc<Notify>) -> Result<LoginView, ApiError> {
        let invalid = |error: s1post_oauth::OAuthError| ApiError::refused(error.to_string());
        let request = self.config.device_request().map_err(invalid)?;
        let exchange = self
            .prepared
            .desk
            .send(request, &[])
            .await
            .map_err(refused)?;
        let code = DeviceCode::read(exchange.response(), now()).map_err(invalid)?;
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
                last = self.poll(&code) => last.unwrap_or_else(|reason| self.failed(reason)),
                () = stop.notified() => LoginView::new(&self.id, LoginState::Cancelled),
                () = sleep(life) => self.failed("mã đã hết hạn trước khi đăng nhập xong. Hãy lấy mã mới"),
            };
            self.finish(last);
        });
        Ok(view)
    }

    async fn poll(&self, code: &DeviceCode) -> Result<LoginView, String> {
        let quiet = Arc::new(QuietPolls(self.prepared.recorder.clone()));
        let desk = self.prepared.desk.heard_by(quiet);
        let mut interval = code.interval;
        let mut breaks = 0;
        loop {
            sleep(Duration::from_secs(interval)).await;
            let request = self.config.poll_request(code);
            let request = request.map_err(|error| error.to_string())?;
            let exchange = match desk.send(request, &[&code.device_code]).await {
                Ok(exchange) => exchange,
                Err(_) if breaks < MOST_BREAKS => {
                    breaks += 1;
                    continue;
                }
                Err(error) => return Err(error.to_string()),
            };
            breaks = 0;
            let answer = DeviceCode::poll(exchange.response(), interval, now());
            match answer.map_err(|error| error.to_string())? {
                Poll::Done(token) => return self.done(&token).map_err(|error| error.message),
                Poll::Wait(next) => interval = next,
            }
        }
    }
}

use std::{sync::Arc, time::Duration};

use s1post_local::now;
use s1post_oauth::{Answer, Authorization, Config, OAuthError, Redirect};
use s1post_runner::TokenError;
use tokio::{
    sync::{Notify, mpsc},
    time::sleep,
};

use super::{Attempt, LoginState, LoginStep, LoginView, Refusal, Returned, listen, port, refused};
use crate::ApiError;

/// Nobody tells the app when the user closes the browser tab, so give up on its own.
const PATIENCE: Duration = Duration::from_secs(5 * 60);

impl Attempt {
    pub(super) async fn browser(
        self,
        config: Box<Config>,
        (answers, returned): (mpsc::Sender<Returned>, mpsc::Receiver<Returned>),
        stop: Arc<Notify>,
    ) -> Result<LoginView, ApiError> {
        let invalid = |error: OAuthError| ApiError::refused(error.to_string());
        let redirect = Redirect::read(config.redirect_uri.as_deref()).map_err(invalid)?;
        let door = match &redirect {
            Redirect::Local {
                host, port, path, ..
            } => Some((port::open(host, *port, &stop).await?, path.clone())),
            Redirect::Remote(_) => None,
        };
        let port = door.as_ref().map_or(0, |(door, _)| door.port);
        let authorization = Authorization::new(&config, redirect.uri(port)).map_err(invalid)?;
        let checked = self.prepared.desk.check_page(&authorization.url);
        checked.map_err(refused)?;
        let view = LoginView {
            step: Some(LoginStep::Browser {
                url: authorization.url.clone(),
                callback: authorization.redirect_uri.clone(),
                listens: door.is_some(),
            }),
            until: Some(now() + PATIENCE.as_millis() as i64),
            ..LoginView::new(&self.id, LoginState::Waiting)
        };
        let shown = view.clone();
        tokio::spawn(async move {
            let listening = async {
                match door {
                    Some((door, path)) => listen::serve(door, path, answers, self.english).await,
                    None => std::future::pending().await,
                }
            };
            let last = tokio::select! {
                last = self.hear(&config, &authorization, returned, &shown) => last,
                () = listening => self.failed("the app can no longer receive the sign-in response. \
                                               Get the token again"),
                () = stop.notified() => LoginView::new(&self.id, LoginState::Cancelled),
                () = sleep(PATIENCE) => self.failed("the sign-in did not finish within 5 minutes"),
            };
            self.finish(last);
        });
        Ok(view)
    }

    /// Waits until there is a usable answer.
    async fn hear(
        &self,
        config: &Config,
        authorization: &Authorization,
        mut returned: mpsc::Receiver<Returned>,
        view: &LoginView,
    ) -> LoginView {
        while let Some(Returned { address, reply }) = returned.recv().await {
            let answer = match authorization.answer(&address, now()) {
                Ok(answer) => answer,
                Err(error) => {
                    let reason = error.to_string();
                    let still_waiting = !matches!(error, OAuthError::Provider(_));
                    let _ = reply.send(Err(Refusal {
                        reason: reason.clone(),
                        still_waiting,
                    }));
                    if !still_waiting {
                        return self.failed(reason);
                    }
                    self.tell(LoginView {
                        notice: Some(reason),
                        ..view.clone()
                    });
                    continue;
                }
            };
            self.tell(LoginView::new(&self.id, LoginState::Exchanging));
            let last = self
                .redeem(config, authorization, answer)
                .await
                .unwrap_or_else(|reason| self.failed(reason));
            let _ = reply.send(match &last.error {
                Some(reason) => Err(Refusal {
                    reason: reason.clone(),
                    still_waiting: false,
                }),
                None => Ok(()),
            });
            return last;
        }
        LoginView::new(&self.id, LoginState::Cancelled)
    }

    async fn redeem(
        &self,
        config: &Config,
        authorization: &Authorization,
        answer: Answer,
    ) -> Result<LoginView, String> {
        let token = match answer {
            Answer::Token(token) => token,
            Answer::Code(code) => self
                .prepared
                .desk
                .redeem(
                    config,
                    &code,
                    &authorization.redirect_uri,
                    authorization.verifier(),
                )
                .await
                .map_err(|error: TokenError| error.to_string())?,
        };
        self.done(&token).map_err(|error| error.message)
    }
}

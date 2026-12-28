//! Gets tokens with someone at the machine: browser sign-in, device code, or just a button.

mod browser;
mod device;
pub(crate) mod listen;
mod page;
pub(in crate::domain) mod port;
mod prepare;
mod profiles;
mod quiet_polls;
mod sample;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use s1post_oauth::{Grant, Token};
use s1post_runner::{TokenError, TokenInfo};
use serde::{Deserialize, Serialize};
use tokio::sync::{Notify, mpsc, oneshot};
use ts_rs::TS;

use super::{
    request::Compose,
    token::{TokenView, add},
};
use crate::{ApiError, AppEvent, ctx::Ctx, route::Route, space::lock};
use device::Ask;
pub(super) use prepare::prepare;
use prepare::{Prepared, Way};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("login.begin", begin),
        Route::new("login.answer", answer),
        Route::new("login.cancel", cancel),
        Route::new("login.sample", sample::sample),
        Route::new("login.profiles", profiles::profiles),
    ]
}

/// Pending sign-ins of one workspace.
#[derive(Default)]
pub(crate) struct Logins(Mutex<HashMap<String, Waiting>>);

#[derive(Clone)]
struct Waiting {
    stop: Arc<Notify>,
    answers: mpsc::Sender<Returned>,
}

/// The address the browser was sent to, from the listening port or pasted by the user.
pub(in crate::domain) struct Returned {
    pub address: String,
    /// Takes the outcome to answer the sender.
    pub reply: oneshot::Sender<Result<(), Refusal>>,
}

/// Why the answer cannot be used.
pub(in crate::domain) struct Refusal {
    pub reason: String,
    /// The answer is not for this sign-in, so the app keeps waiting.
    pub still_waiting: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LoginState {
    /// Waits for the user to do what `step` says.
    Waiting,
    /// Exchanging the code for a token.
    Exchanging,
    Done,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LoginView {
    /// A name the UI gives.
    pub id: String,
    pub state: LoginState,
    pub step: Option<LoginStep>,
    /// When the app stops waiting, Unix milliseconds.
    pub until: Option<i64>,
    /// An answer was rejected but the app is still waiting.
    pub notice: Option<String>,
    pub error: Option<String>,
    pub token: Option<TokenView>,
}

/// What the user has to do.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum LoginStep {
    Browser {
        /// The sign-in page to open.
        url: String,
        /// Where the browser returns.
        callback: String,
        /// The app receives the answer itself. Otherwise catch it in the sign-in window or paste
        /// it.
        listens: bool,
    },
    Device {
        code: String,
        page: String,
        /// The page with the code filled in.
        filled_page: Option<String>,
    },
}

impl LoginView {
    fn new(id: &str, state: LoginState) -> Self {
        Self {
            id: id.to_owned(),
            state,
            step: None,
            until: None,
            notice: None,
            error: None,
            token: None,
        }
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct BeginLogin {
    /// A name the UI gives, to follow and cancel.
    login: String,
    /// The request needing the token. Only its auth, location and environment are used.
    request: Compose,
    /// Language of the page shown in the browser after sign-in.
    language: Option<String>,
}

/// One token fetch in progress.
#[derive(Clone)]
struct Attempt {
    ctx: Ctx,
    id: String,
    /// Whose token it will be.
    info: TokenInfo,
    prepared: Arc<Prepared>,
    english: bool,
}

/// Types needing no sign-in give the token at once. Others return what to do, then report through
/// [`AppEvent::LoginChanged`].
async fn begin(ctx: Ctx, params: BeginLogin) -> Result<LoginView, ApiError> {
    let space = ctx.space()?.clone();
    let BeginLogin {
        login: id,
        request,
        language,
    } = params;
    let prepared = Arc::new(prepare(&ctx, &request, Some(&id)).await?);
    let way = prepared.way()?;
    let (answers, returned) = mpsc::channel(4);
    let stop = Arc::new(Notify::new());
    let waiting = Waiting {
        stop: stop.clone(),
        answers: answers.clone(),
    };
    lock(&space.logins.0).insert(id.clone(), waiting);
    let attempt = Attempt {
        ctx,
        id: id.clone(),
        english: language.is_some_and(|language| language.starts_with("en")),
        info: prepared.info(&way),
        prepared: prepared.clone(),
    };
    let own = attempt.clone();
    let begin = async {
        match way {
            Way::Aws(sso) => {
                let ask = Ask::aws(&own.prepared.desk, &sso).await?;
                own.device(ask, stop.clone()).await
            }
            Way::OAuth(config) if config.grant == Grant::DeviceCode => {
                let ask = Ask::oauth(&own.prepared.desk, config).await?;
                own.device(ask, stop.clone()).await
            }
            Way::OAuth(config) if config.grant.needs_person() => {
                own.browser(config, (answers, returned), stop.clone()).await
            }
            Way::OAuth(config) => {
                let token = own.prepared.desk.fetch(&config).await.map_err(refused)?;
                own.done(&token)
            }
        }
    };
    let begun = stoppable(begin, &stop, &id).await;
    if begun
        .as_ref()
        .map_or(true, |view| view.state != LoginState::Waiting)
    {
        attempt.forget();
    }
    begun
}

async fn stoppable(
    work: impl Future<Output = Result<LoginView, ApiError>>,
    stop: &Notify,
    id: &str,
) -> Result<LoginView, ApiError> {
    tokio::select! {
        result = work => result,
        () = stop.notified() => Ok(LoginView::new(id, LoginState::Cancelled)),
    }
}

fn refused(error: TokenError) -> ApiError {
    ApiError::refused(error.to_string())
}

impl Attempt {
    /// Stores the token and returns the final step.
    fn done(&self, token: &Token) -> Result<LoginView, ApiError> {
        let space = &self.ctx.space()?.id;
        let token = add(&self.ctx.app, space, &self.info, token)?;
        Ok(LoginView {
            token: Some(token),
            ..LoginView::new(&self.id, LoginState::Done)
        })
    }

    fn failed(&self, reason: impl ToString) -> LoginView {
        LoginView {
            error: Some(reason.to_string()),
            ..LoginView::new(&self.id, LoginState::Failed)
        }
    }

    fn tell(&self, login: LoginView) {
        self.ctx.emit(AppEvent::LoginChanged { login });
    }

    fn forget(&self) {
        if let Some(space) = &self.ctx.space {
            lock(&space.logins.0).remove(&self.id);
        }
    }

    /// Reports the final outcome.
    fn finish(&self, last: LoginView) {
        self.forget();
        self.tell(last);
    }
}

#[derive(Deserialize, TS)]
struct LoginAnswer {
    login: String,
    /// The whole browser address after signing in.
    address: String,
}

/// The address the user pasted, or the sign-in window caught.
async fn answer(ctx: Ctx, params: LoginAnswer) -> Result<(), ApiError> {
    let gone = || ApiError::not_found("this sign-in has ended. Get the token again");
    let waiting = lock(&ctx.space()?.logins.0).get(&params.login).cloned();
    let (reply, result) = oneshot::channel();
    let returned = Returned {
        address: params.address,
        reply,
    };
    let answers = waiting.ok_or_else(gone)?.answers;
    answers.send(returned).await.map_err(|_| gone())?;
    let result = result.await.map_err(|_| gone())?;
    result.map_err(|refusal| ApiError::refused(refusal.reason))
}

#[derive(Deserialize, TS)]
struct LoginOf {
    login: String,
}

/// `false` when that sign-in had already finished.
async fn cancel(ctx: Ctx, params: LoginOf) -> Result<bool, ApiError> {
    let waiting = lock(&ctx.space()?.logins.0).remove(&params.login);
    Ok(waiting
        .inspect(|waiting| waiting.stop.notify_one())
        .is_some())
}

//! Signing in on the server's own page: the app opens it in the browser and waits for the code.

use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use apivo_core::APP_NAME;
use apivo_remote::{Browser, Remote, Server};
use apivo_wire::ClientKind;
use serde::{Deserialize, Serialize};
use tokio::{sync::Notify, time::timeout};
use ts_rs::TS;

use super::{ServerView, failure, keep, reach};
use crate::{
    ApiError,
    ctx::Ctx,
    route::Route,
};

/// Long enough to find the password and the phone.
const PATIENCE: Duration = Duration::from_secs(5 * 60);

/// The one browser sign-in under way. Starting another gives the earlier one up, so a box closed
/// without a word cannot leave a port open for ever.
#[derive(Default)]
pub(crate) struct Slot(Mutex<Option<Waiting>>);

struct Waiting {
    id: String,
    /// Taken by whoever waits for it.
    browser: Option<Browser>,
    stop: Arc<Notify>,
    server: String,
    remote: Remote,
    at: Server,
}

impl Slot {
    fn held(&self) -> std::sync::MutexGuard<'_, Option<Waiting>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn put(&self, next: Option<Waiting>) {
        if let Some(earlier) = std::mem::replace(&mut *self.held(), next) {
            earlier.stop.notify_one();
        }
    }
}

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("remote.browserStart", start),
        Route::new("remote.browserWait", wait),
        Route::new("remote.browserCancel", cancel),
    ]
}

#[derive(Deserialize, TS)]
struct BrowserStart {
    /// The server ID the user was shown.
    server: String,
    address: String,
}

#[derive(Serialize, TS)]
struct BrowserPage {
    /// Pass it to `remote.browserWait` and `remote.browserCancel`.
    id: String,
    /// The page to open in the browser.
    url: String,
}

async fn start(ctx: Ctx, params: BrowserStart) -> Result<BrowserPage, ApiError> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    // No fingerprint: a server that needs one would get a warning in the browser.
    let (remote, at) = reach(&ctx, &params.server, &params.address, None).await?;
    let hello = remote.hello().await.map_err(failure)?;
    if !hello.sign_in.iter().any(|way| way == "browser") {
        return Err(ApiError::refused(
            "this server has no sign-in page; type your password here instead",
        ));
    }
    let name = format!("{APP_NAME} ({})", std::env::consts::OS);
    let browser = Browser::start(&at, ClientKind::App, &name)
        .await
        .map_err(|error| {
            ApiError::refused(format!("cannot wait for the browser: {error}"))
        })?;
    let page = BrowserPage {
        id: NEXT.fetch_add(1, Ordering::Relaxed).to_string(),
        url: browser.url().to_owned(),
    };
    ctx.app.sync().browser().put(Some(Waiting {
        id: page.id.clone(),
        browser: Some(browser),
        stop: Arc::default(),
        server: params.server,
        remote,
        at,
    }));
    Ok(page)
}

#[derive(Deserialize, TS)]
struct BrowserId {
    id: String,
}

fn given_up() -> ApiError {
    ApiError::refused("this sign-in was cancelled")
}

async fn wait(ctx: Ctx, params: BrowserId) -> Result<ServerView, ApiError> {
    let taken = {
        let slot = ctx.app.sync().browser();
        let mut held = slot.held();
        let waiting = held.as_mut().filter(|one| one.id == params.id);
        waiting.and_then(|one| {
            let browser = one.browser.take()?;
            Some((
                browser,
                one.stop.clone(),
                one.server.clone(),
                one.remote.clone(),
                one.at.clone(),
            ))
        })
    };
    let (browser, stop, server, remote, at) = taken.ok_or_else(given_up)?;
    let back = tokio::select! {
        back = timeout(PATIENCE, browser.back()) => back,
        () = stop.notified() => return Err(given_up()),
    };
    let asked = back
        .map_err(|_| ApiError::refused("nobody signed in within 5 minutes; start again"))?
        .map_err(|error| ApiError::refused(format!("cannot hear the browser: {error}")))?;
    let signed = remote.token(&asked).await.map_err(failure)?;
    let login = signed.me.account.login.clone().unwrap_or_default();
    keep(&ctx, server, &at, signed, login)
}

async fn cancel(ctx: Ctx, params: BrowserId) -> Result<(), ApiError> {
    let slot = ctx.app.sync().browser();
    let is_current = slot.held().as_ref().is_some_and(|one| one.id == params.id);
    if is_current {
        slot.put(None);
    }
    Ok(())
}

//! Sign-ins that must wait: the user acts in the browser or confirms a code.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use s1post_keystore::{Browser, Keeper};
use s1post_local::now;
use s1post_oauth::Redirect;
use tokio::{
    sync::{Notify, mpsc},
    time::sleep,
};

use super::signin::{Attempt, KeystoreSignInState, KeystoreSignInView, failed};
use crate::{
    ApiError,
    domain::login::{
        Refusal, Returned, listen,
        port::{self, Door},
    },
    space::lock,
};

/// Nobody tells the app when the user closes the browser tab, so give up on its own.
const PATIENCE: Duration = Duration::from_secs(5 * 60);

/// Sign-ins waiting on a browser or device code, one per connection.
#[derive(Default)]
pub(crate) struct SignInFlows(Mutex<HashMap<String, Arc<Notify>>>);

impl SignInFlows {
    pub fn is_running(&self, store: &str) -> bool {
        lock(&self.0).contains_key(store)
    }

    fn begin(&self, store: &str) -> Arc<Notify> {
        self.stop(store);
        let stop = Arc::new(Notify::new());
        lock(&self.0).insert(store.to_owned(), stop.clone());
        stop
    }

    pub fn stop(&self, store: &str) {
        if let Some(stop) = lock(&self.0).remove(store) {
            stop.notify_one();
        }
    }

    pub fn stop_all(&self) {
        for (_, stop) in lock(&self.0).drain() {
            stop.notify_one();
        }
    }

    /// Removes only this one, not a later one that took its place.
    fn end(&self, store: &str, own: &Arc<Notify>) {
        let mut flows = lock(&self.0);
        if flows.get(store).is_some_and(|stop| Arc::ptr_eq(stop, own)) {
            flows.remove(store);
        }
    }
}

impl Attempt {
    pub async fn browser(self) -> Result<KeystoreSignInView, ApiError> {
        let invalid = |error: s1post_oauth::OAuthError| ApiError::refused(error.to_string());
        let typed = Keeper::redirect(&self.store);
        let redirect = Redirect::read(typed.as_deref()).map_err(invalid)?;
        let Redirect::Local {
            host, port, path, ..
        } = &redirect
        else {
            return Err(ApiError::refused(
                "the connection's callback address must be on this machine, such as http://localhost:8250/oidc/callback",
            ));
        };
        let stop = self.ctx.app.keystores().flows.begin(&self.store.id);
        let opened = async {
            let door = port::open(host, *port, &stop).await?;
            let browser = self.page(redirect.uri(door.port)).await?;
            Ok::<_, ApiError>((door, browser))
        };
        let (door, browser): (Door, Browser) = match opened.await {
            Ok(opened) => opened,
            // Nobody is waiting, so do not leave the store showing "signing in" forever.
            Err(error) => {
                self.ctx.app.keystores().flows.end(&self.store.id, &stop);
                self.ctx.app.vault_changed();
                return Err(error);
            }
        };
        let view = KeystoreSignInView {
            url: Some(browser.url.clone()),
            until: Some(now() + PATIENCE.as_millis() as i64),
            ..self.view(KeystoreSignInState::Waiting)
        };
        let english = self.ctx.app.settings().language == crate::settings::Language::En;
        let (answers, mut returned) = mpsc::channel::<Returned>(4);
        let path = path.clone();
        tokio::spawn(async move {
            let hear = async {
                let (address, reply) = loop {
                    let Some(Returned { address, reply }) = returned.recv().await else {
                        return Err("the app can no longer receive the sign-in response".to_owned());
                    };
                    let Some(reason) = browser.stray(&address) else {
                        break (address, reply);
                    };
                    let _ = reply.send(Err(Refusal {
                        reason,
                        still_waiting: true,
                    }));
                };
                let desk = self.desk();
                let done = self
                    .keeper
                    .finish_browser(&self.store, &browser, &address, &desk)
                    .await
                    .map_err(|trouble| trouble.message);
                let _ = reply.send(done.clone().map_err(|reason| Refusal {
                    reason,
                    still_waiting: false,
                }));
                done
            };
            let result = tokio::select! {
                result = hear => Some(result),
                () = listen::serve(door, path, answers, english) => {
                    Some(Err("the app can no longer receive the sign-in response".to_owned()))
                }
                () = stop.notified() => None,
                () = sleep(PATIENCE) => Some(Err("the sign-in did not finish within 5 minutes".to_owned())),
            };
            self.ctx.app.keystores().flows.end(&self.store.id, &stop);
            match result {
                Some(result) => self.end(result),
                None => self.tell(self.view(KeystoreSignInState::Cancelled)),
            }
        });
        Ok(view)
    }

    /// The sign-in page to open.
    async fn page(&self, redirect_uri: String) -> Result<Browser, ApiError> {
        let begun = self
            .keeper
            .begin_browser(&self.store, redirect_uri, &self.desk())
            .await;
        let browser = begun.map_err(|trouble| failed(&self.store.id, trouble))?;
        if !(browser.url.starts_with("https://") || browser.url.starts_with("http://")) {
            return Err(ApiError::refused(
                "the store gave a sign-in page that is not a web address, so it was not opened",
            ));
        }
        Ok(browser)
    }

    pub async fn device(self) -> Result<KeystoreSignInView, ApiError> {
        let desk = self.desk();
        let device = self
            .keeper
            .begin_device(&self.store, &desk)
            .await
            .map_err(|trouble| failed(&self.store.id, trouble))?;
        let view = KeystoreSignInView {
            url: Some(device.url.clone()),
            code: Some(device.code.clone()),
            until: Some(device.until),
            ..self.view(KeystoreSignInState::Waiting)
        };
        let stop = self.ctx.app.keystores().flows.begin(&self.store.id);
        tokio::spawn(async move {
            let poll = async {
                let mut wait = device.interval;
                loop {
                    sleep(Duration::from_secs(wait)).await;
                    if now() >= device.until {
                        return Err("the sign-in code has expired".to_owned());
                    }
                    let desk = self.desk();
                    match self.keeper.poll_device(&self.store, &device, &desk).await {
                        Ok(Some(next)) => wait = next,
                        Ok(None) => return Ok(()),
                        Err(trouble) => return Err(trouble.message),
                    }
                }
            };
            let result = tokio::select! {
                result = poll => Some(result),
                () = stop.notified() => None,
            };
            self.ctx.app.keystores().flows.end(&self.store.id, &stop);
            match result {
                Some(result) => self.end(result),
                None => self.tell(self.view(KeystoreSignInState::Cancelled)),
            }
        });
        Ok(view)
    }
}

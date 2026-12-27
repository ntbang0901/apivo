//! Đăng nhập một kết nối: trên trình duyệt, bằng mã thiết bị, hay gõ mã, mật khẩu, token.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use s1post_keystore::{
    Browser, Keeper, PASSWORD, SECRET_ID, Step, Store, TOKEN, Trouble, TroubleKind,
};
use s1post_local::{Key, StoreSecret, now};
use s1post_oauth::Redirect;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::{
    sync::{Notify, mpsc},
    time::sleep,
};
use ts_rs::TS;

use super::{Desk, desk, manage::KeystoreId};
use crate::{
    ApiError, AppEvent, ErrorCode,
    ctx::Ctx,
    domain::login::{
        Refusal, Returned, listen,
        port::{self, Door},
    },
    route::Route,
    space::lock,
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("keystore.signIn", sign_in),
        Route::new("keystore.answer", answer),
        Route::new("keystore.cancel", cancel),
        Route::new("keystore.signOut", sign_out),
    ]
}

/// Người dùng đóng tab trình duyệt thì không ai báo cho app biết, nên phải tự thôi chờ.
const PATIENCE: Duration = Duration::from_secs(5 * 60);

/// Lỗi của kho ở dạng giao diện hiểu: cần đăng nhập thì có mã riêng.
pub(super) fn failed(store: &str, trouble: Trouble) -> ApiError {
    let (code, kind) = match trouble.kind {
        TroubleKind::SignIn | TroubleKind::Code => (ErrorCode::KeystoreSignIn, "signIn"),
        TroubleKind::NoTool => (ErrorCode::Refused, "noTool"),
        TroubleKind::Mount => (ErrorCode::Refused, "mount"),
        _ => (ErrorCode::Refused, "other"),
    };
    ApiError {
        code,
        message: trouble.message,
        detail: Some(json!({ "store": store, "trouble": kind })),
    }
}

/// Những lần đăng nhập đang chờ trình duyệt hay mã thiết bị, mỗi kết nối một lần.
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

    /// Chỉ bỏ đúng lần này, không đụng lần sau đã thay chỗ.
    fn end(&self, store: &str, own: &Arc<Notify>) {
        let mut flows = lock(&self.0);
        if flows.get(store).is_some_and(|stop| Arc::ptr_eq(stop, own)) {
            flows.remove(store);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum KeystoreSignInState {
    /// Chờ người dùng làm bước trong `step`.
    Waiting,
    Done,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeystoreSignInView {
    /// ID của kết nối.
    pub store: String,
    pub step: Step,
    pub state: KeystoreSignInState,
    /// Trang phải mở.
    pub url: Option<String>,
    /// Mã phải xác nhận trên trang đó.
    pub code: Option<String>,
    #[ts(type = "number | null")]
    pub until: Option<i64>,
    pub error: Option<String>,
}

impl KeystoreSignInView {
    fn new(store: &str, step: Step, state: KeystoreSignInState) -> Self {
        Self {
            store: store.to_owned(),
            step,
            state,
            url: None,
            code: None,
            until: None,
            error: None,
        }
    }
}

struct Attempt {
    ctx: Ctx,
    key: Key,
    store: Store,
    keeper: Arc<Keeper>,
    step: Step,
}

impl Attempt {
    async fn new(ctx: Ctx, id: &str) -> Result<Self, ApiError> {
        let key = ctx.vault_key().await?;
        let store = desk::open_store(&ctx.app, &key, id)?;
        let keeper = ctx.app.keeper()?;
        let step = keeper
            .step(&store)
            .ok_or_else(|| ApiError::refused("kho này không có gì phải đăng nhập"))?;
        Ok(Self {
            ctx,
            key,
            store,
            keeper,
            step,
        })
    }

    fn desk(&self) -> Desk {
        Desk::new(&self.ctx, self.key.clone())
    }

    fn view(&self, state: KeystoreSignInState) -> KeystoreSignInView {
        KeystoreSignInView::new(&self.store.id, self.step, state)
    }

    fn tell(&self, view: KeystoreSignInView) {
        let event = AppEvent::KeystoreSignIn { view };
        self.ctx.app.emit(None, event);
    }

    /// Đăng nhập xong: request đang chờ đi tiếp.
    fn signed_in(&self) {
        self.ctx.app.keystores().note(&self.store.id, None);
        self.ctx.app.asks().signed_in(&self.store.id);
        self.tell(self.view(KeystoreSignInState::Done));
        self.ctx.app.vault_changed();
    }

    fn end(&self, result: Result<(), String>) {
        match result {
            Ok(()) => self.signed_in(),
            Err(error) => {
                self.tell(KeystoreSignInView {
                    error: Some(error),
                    ..self.view(KeystoreSignInState::Failed)
                });
                self.ctx.app.vault_changed();
            }
        }
    }

    async fn browser(self) -> Result<KeystoreSignInView, ApiError> {
        let invalid = |error: s1post_oauth::OAuthError| ApiError::refused(error.to_string());
        let typed = Keeper::redirect(&self.store);
        let redirect = Redirect::read(typed.as_deref()).map_err(invalid)?;
        let Redirect::Local {
            host, port, path, ..
        } = &redirect
        else {
            return Err(ApiError::refused(
                "địa chỉ callback của kết nối phải ở máy này, như http://localhost:8250/oidc/callback",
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
            // Không còn ai chờ, đừng để kho hiện "Đang đăng nhập" mãi.
            Err(error) => {
                self.ctx.app.keystores().flows.end(&self.store.id, &stop);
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
                        return Err("app không nghe được câu trả lời nữa".to_owned());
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
                    Some(Err("app không nghe được câu trả lời nữa".to_owned()))
                }
                () = stop.notified() => None,
                () = sleep(PATIENCE) => Some(Err("đã chờ 5 phút mà chưa thấy đăng nhập xong".to_owned())),
            };
            self.ctx.app.keystores().flows.end(&self.store.id, &stop);
            match result {
                Some(result) => self.end(result),
                None => self.tell(self.view(KeystoreSignInState::Cancelled)),
            }
        });
        Ok(view)
    }

    /// Trang đăng nhập phải mở.
    async fn page(&self, redirect_uri: String) -> Result<Browser, ApiError> {
        let begun = self
            .keeper
            .begin_browser(&self.store, redirect_uri, &self.desk())
            .await;
        let browser = begun.map_err(|trouble| failed(&self.store.id, trouble))?;
        if !(browser.url.starts_with("https://") || browser.url.starts_with("http://")) {
            return Err(ApiError::refused(
                "kho đưa một trang đăng nhập không phải địa chỉ web nên app không mở",
            ));
        }
        Ok(browser)
    }

    /// Thay một khóa đăng nhập đang cất.
    fn keep(&mut self, name: &str, value: &str) -> Result<(), ApiError> {
        let credentials = &mut self.store.credentials;
        credentials.0.insert(name.to_owned(), value.to_owned());
        let text = serde_json::to_string(credentials)?;
        let secret = StoreSecret::Credentials;
        let db = self.ctx.db();
        db.set_store_secret(&self.key, &self.store.id, secret, Some(&text))?;
        Ok(())
    }

    async fn device(self) -> Result<KeystoreSignInView, ApiError> {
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
                        return Err("mã đăng nhập đã hết hạn".to_owned());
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

/// Bắt đầu đăng nhập. Bước gõ tay thì chỉ trả về bước, chờ `keystore.answer`.
async fn sign_in(ctx: Ctx, params: KeystoreId) -> Result<KeystoreSignInView, ApiError> {
    let attempt = Attempt::new(ctx.clone(), &params.id).await?;
    let view = match attempt.step {
        Step::Browser => attempt.browser().await?,
        Step::Device => attempt.device().await?,
        Step::Code | Step::Password | Step::Token | Step::SecretId => {
            return Ok(attempt.view(KeystoreSignInState::Waiting));
        }
    };
    // Danh sách kho ở mọi cửa sổ hiện là đang đăng nhập.
    ctx.app.vault_changed();
    Ok(view)
}

#[derive(Deserialize, TS)]
struct AnswerKeystore {
    id: String,
    /// Mã MFA, mật khẩu, token hoặc Secret ID mới.
    value: String,
}

async fn answer(ctx: Ctx, params: AnswerKeystore) -> Result<(), ApiError> {
    let mut attempt = Attempt::new(ctx, &params.id).await?;
    if params.value.is_empty() {
        return Err(ApiError::invalid("chưa gõ gì"));
    }
    let desk = attempt.desk();
    match attempt.step {
        Step::Code | Step::Password => {
            attempt
                .keeper
                .enter(&attempt.store, &params.value, &desk)
                .await
                .map_err(|trouble| ApiError::refused(trouble.message))?;
            // Đang cất một mật khẩu thì mật khẩu vừa dùng được là bản mới của nó.
            if attempt.step == Step::Password && attempt.store.credentials.get(PASSWORD).is_some() {
                attempt.keep(PASSWORD, &params.value)?;
            }
        }
        Step::Token | Step::SecretId => {
            let name = match attempt.step {
                Step::Token => TOKEN,
                _ => SECRET_ID,
            };
            attempt.keep(name, params.value.trim())?;
            attempt.keeper.sign_out(&attempt.store, &desk);
        }
        Step::Browser | Step::Device => {
            return Err(ApiError::refused("kho này đăng nhập trên trình duyệt"));
        }
    }
    attempt.signed_in();
    Ok(())
}

async fn cancel(ctx: Ctx, params: KeystoreId) -> Result<(), ApiError> {
    ctx.app.keystores().flows.stop(&params.id);
    ctx.app.vault_changed();
    Ok(())
}

async fn sign_out(ctx: Ctx, params: KeystoreId) -> Result<(), ApiError> {
    let key = ctx.vault_key().await?;
    let store = desk::open_store(&ctx.app, &key, &params.id)?;
    ctx.app.keystores().flows.stop(&store.id);
    ctx.app.keystores().note(&store.id, None);
    ctx.app.keeper()?.sign_out(&store, &Desk::new(&ctx, key));
    ctx.app.vault_changed();
    Ok(())
}

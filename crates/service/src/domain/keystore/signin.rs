//! Đăng nhập một kết nối: trên trình duyệt, bằng mã thiết bị, hay gõ mã, mật khẩu, token.

use std::sync::Arc;

use s1post_keystore::{Keeper, PASSWORD, SECRET_ID, Step, Store, TOKEN, Trouble, TroubleKind};
use s1post_local::{Key, StoreSecret};
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use super::{Desk, desk, manage::KeystoreId};
use crate::{ApiError, AppEvent, ErrorCode, ctx::Ctx, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("keystore.signIn", sign_in),
        Route::new("keystore.answer", answer),
        Route::new("keystore.cancel", cancel),
        Route::new("keystore.signOut", sign_out),
    ]
}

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

pub(super) struct Attempt {
    pub ctx: Ctx,
    pub key: Key,
    pub store: Store,
    pub keeper: Arc<Keeper>,
    pub step: Step,
}

impl Attempt {
    async fn new(ctx: Ctx, id: &str) -> Result<Self, ApiError> {
        let key = ctx.vault_key().await?;
        let store = desk::open_store(&ctx.app, &key, id)?;
        let keeper = ctx.app.keeper()?;
        let step = keeper
            .step(&store)
            .ok_or_else(|| ApiError::refused("this store needs no sign-in"))?;
        Ok(Self {
            ctx,
            key,
            store,
            keeper,
            step,
        })
    }

    pub fn desk(&self) -> Desk {
        Desk::new(&self.ctx, self.key.clone())
    }

    pub fn view(&self, state: KeystoreSignInState) -> KeystoreSignInView {
        KeystoreSignInView::new(&self.store.id, self.step, state)
    }

    pub fn tell(&self, view: KeystoreSignInView) {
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

    pub fn end(&self, result: Result<(), String>) {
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
        return Err(ApiError::invalid("nothing was entered"));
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
            return Err(ApiError::refused("this store signs in with the browser"));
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

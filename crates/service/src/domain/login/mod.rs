//! Lấy token khi có người ngồi trước máy: đăng nhập trên trình duyệt, bằng mã thiết bị, hay chỉ bấm nút.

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

/// Các lần đăng nhập đang chờ của một workspace.
#[derive(Default)]
pub(crate) struct Logins(Mutex<HashMap<String, Waiting>>);

#[derive(Clone)]
struct Waiting {
    stop: Arc<Notify>,
    answers: mpsc::Sender<Returned>,
}

/// Địa chỉ trình duyệt được đưa về, từ cổng app đang nghe hoặc do người dùng dán.
pub(in crate::domain) struct Returned {
    pub address: String,
    /// Nhận kết quả để trả lời nơi gửi tới.
    pub reply: oneshot::Sender<Result<(), Refusal>>,
}

/// Vì sao không dùng được câu trả lời.
pub(in crate::domain) struct Refusal {
    pub reason: String,
    /// Câu trả lời không thuộc về lần đăng nhập này nên app vẫn chờ tiếp.
    pub still_waiting: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LoginState {
    /// Chờ người dùng làm bước trong `step`.
    Waiting,
    /// Đang đổi mã lấy token.
    Exchanging,
    Done,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LoginView {
    /// Tên do giao diện đặt.
    pub id: String,
    pub state: LoginState,
    pub step: Option<LoginStep>,
    /// Lúc app thôi chờ, mili giây từ 1970.
    pub until: Option<i64>,
    /// Có câu trả lời bị từ chối nhưng app vẫn chờ.
    pub notice: Option<String>,
    pub error: Option<String>,
    pub token: Option<TokenView>,
}

/// Việc người dùng phải làm.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum LoginStep {
    Browser {
        /// Trang đăng nhập phải mở.
        url: String,
        /// Nơi trình duyệt quay về.
        callback: String,
        /// App tự nhận được câu trả lời. Không thì phải bắt ở cửa sổ đăng nhập, hoặc dán tay.
        listens: bool,
    },
    Device {
        code: String,
        page: String,
        /// Trang đã điền sẵn mã.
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
    /// Tên do giao diện đặt, để theo dõi và hủy.
    login: String,
    /// Request cần token. Chỉ phần xác thực, chỗ đứng và môi trường của nó được dùng.
    request: Compose,
    /// Ngôn ngữ của trang hiện trên trình duyệt sau khi đăng nhập.
    language: Option<String>,
}

/// Một lần lấy token đang diễn ra.
#[derive(Clone)]
struct Attempt {
    ctx: Ctx,
    id: String,
    /// Token sắp có là của ai.
    info: TokenInfo,
    prepared: Arc<Prepared>,
    english: bool,
}

/// Kiểu không cần người đăng nhập thì có token ngay. Kiểu còn lại trả về việc phải làm, rồi báo tiếp qua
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
    /// Cất token rồi trả về bước cuối.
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

    /// Báo kết quả cuối cùng.
    fn finish(&self, last: LoginView) {
        self.forget();
        self.tell(last);
    }
}

#[derive(Deserialize, TS)]
struct LoginAnswer {
    login: String,
    /// Cả địa chỉ trên thanh trình duyệt sau khi đăng nhập xong.
    address: String,
}

/// Địa chỉ người dùng dán, hoặc cửa sổ đăng nhập bắt được.
async fn answer(ctx: Ctx, params: LoginAnswer) -> Result<(), ApiError> {
    let gone = || ApiError::not_found("lần đăng nhập này đã kết thúc. Hãy bấm lấy token lại");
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

/// `false` khi lần đăng nhập đó đã xong từ trước.
async fn cancel(ctx: Ctx, params: LoginOf) -> Result<bool, ApiError> {
    let waiting = lock(&ctx.space()?.logins.0).remove(&params.login);
    Ok(waiting
        .inspect(|waiting| waiting.stop.notify_one())
        .is_some())
}

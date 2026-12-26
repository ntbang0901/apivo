//! Lời gọi không phải HTTP, như gRPC. Engine lo biến, két, câu hỏi, xác thực và giới hạn như với mọi
//! request; việc nói giao thức là của một [`Caller`] do nơi gọi đăng ký.

use std::{
    fmt,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use bytes::Bytes;
use s1post_core::{Auth, Connection, Headers, Scopes, WireUrl};
use s1post_http::{Client, HttpError, SendOptions};
use s1post_model::{Param, RequestDef};
use serde_json::Value;
use tokio::sync::{Notify, mpsc};

use crate::{Items, item::Turn, session::Session};

#[async_trait]
pub trait Caller: Send + Sync + fmt::Debug {
    /// Trùng với [`s1post_model::CallDef::kind`] của những mục nó gọi được.
    fn kind(&self) -> &'static str;

    async fn call(&self, call: Call) -> Result<Answer, CallError>;
}

pub struct Call {
    /// Tài liệu của mục, mọi chuỗi đã thay biến trừ `raw`.
    pub doc: Value,
    /// Các đoạn chữ còn nguyên biến. Thay bằng [`Call::fill`] đúng lúc dùng tới.
    pub raw: Vec<String>,
    pub url: String,
    /// Header của mục, đã thay biến.
    pub headers: Vec<(String, String)>,
    /// Đã thay biến, đã có token khi kiểu đó cần xin.
    pub auth: Option<Auth>,
    pub client: Client,
    pub options: SendOptions,
    /// Những mục trong két đã vào địa chỉ, header hay xác thực.
    pub gate: Items,
    pub fill: Fill,
    /// `None` khi không có ai xem và điều khiển, như lúc chạy cả bộ.
    pub viewer: Option<Viewer>,
}

/// Thay biến cho một đoạn chữ vào lúc bất kỳ trong lời gọi, đi đúng vòng của request.
#[derive(Clone)]
pub struct Fill {
    pub(crate) session: Arc<Session>,
    pub(crate) step: usize,
    pub(crate) turn: Turn,
    pub(crate) scopes: Scopes,
}

pub struct Filled {
    pub text: String,
    /// Những mục trong két đã đưa giá trị vào đoạn này.
    pub items: Items,
}

impl Fill {
    pub async fn text(&self, text: &str) -> Result<Filled, String> {
        let def = RequestDef {
            method: "POST".into(),
            headers: vec![Param {
                key: "x".into(),
                value: Some(text.to_owned()),
                ..Param::default()
            }],
            ..RequestDef::default()
        };
        let step = &self.session.steps[self.step];
        let (filled, items) = self
            .session
            .substitute(step, self.turn.clone(), self.scopes.clone(), &def)
            .await?;
        if !filled.failed.is_empty() {
            return Err(filled.failed.join("\n"));
        }
        // Tin soạn sau khi đã bấm Gọi có thể mang câu hỏi mới; gửi nguyên chữ `{{?…}}` là sai.
        if let Some(name) = filled.unanswered.first() {
            return Err(format!(
                "câu hỏi {name} chưa được trả lời, hãy gọi lại để trả lời"
            ));
        }
        let value = filled.def.headers.into_iter().next();
        Ok(Filled {
            text: value.and_then(|header| header.value).unwrap_or_default(),
            items: Items::new(items),
        })
    }
}

/// Người đang xem và điều khiển một lời gọi.
#[derive(Clone)]
pub struct Viewer {
    live: Arc<dyn Live>,
    stop: Arc<Notify>,
    /// Lời gọi lấy ra lúc bắt đầu.
    inbox: Arc<Mutex<Option<mpsc::UnboundedReceiver<Say>>>>,
}

impl Viewer {
    /// Trả kèm đầu gửi lệnh vào lời gọi.
    pub fn new(live: Arc<dyn Live>, stop: Arc<Notify>) -> (Self, mpsc::UnboundedSender<Say>) {
        let (say, inbox) = mpsc::unbounded_channel();
        let viewer = Self {
            live,
            stop,
            inbox: Arc::new(Mutex::new(Some(inbox))),
        };
        (viewer, say)
    }

    pub fn tell(&self, signal: Signal<'_>) {
        self.live.on(signal);
    }

    /// Đợi tới khi người dùng bấm Hủy.
    pub async fn stopped(&self) {
        self.stop.notified().await;
    }

    pub fn take_inbox(&self) -> Option<mpsc::UnboundedReceiver<Say>> {
        self.inbox
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

impl fmt::Debug for Viewer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Viewer")
    }
}

/// Người dùng làm gì trong lúc luồng đang mở.
#[derive(Debug, PartialEq, Eq)]
pub enum Say {
    /// Chữ của một tin, còn nguyên biến.
    Message(String),
    Finish,
}

pub trait Live: Send + Sync {
    fn on(&self, signal: Signal<'_>);
}

/// Chuyện xảy ra trong lúc gọi, báo ngay cho người đang xem.
#[derive(Debug)]
pub enum Signal<'a> {
    Opened {
        url: &'a WireUrl,
        /// Header đã đi.
        sent: &'a Headers,
        connection: &'a Connection,
    },
    /// Header của server.
    Answered { headers: &'a Headers },
    Message {
        outgoing: bool,
        text: &'a str,
        /// Số byte trên dây.
        size: u64,
    },
    /// Chuyện của luồng: kết thúc gửi, đóng.
    Notice(&'a str),
}

/// Kết quả của một lời gọi đã tới được server.
#[derive(Clone, Debug)]
pub struct Answer {
    /// Phần riêng của giao thức, cho giao diện và báo cáo.
    pub view: Value,
    /// Nội dung nhận được, ở dạng xem như body của response.
    pub body: Bytes,
    pub url: WireUrl,
    pub sent: Headers,
    pub headers: Headers,
    pub trailers: Headers,
    pub connection: Option<Connection>,
    pub dns: Option<Duration>,
    pub tcp: Option<Duration>,
    pub tls: Option<Duration>,
    pub first_byte: Option<Duration>,
    pub total: Duration,
    pub notes: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum CallError {
    /// Lời gọi còn sai nên chưa đi.
    #[error("{0}")]
    NotSent(String),
    #[error(transparent)]
    Failed(#[from] HttpError),
}

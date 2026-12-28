//! Các phiên đang giữ của một workspace.

use std::{
    collections::HashMap,
    mem,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use bytes::Bytes;
use s1post_core::WireUrl;
use s1post_inspect::payload::PayloadKind;
use s1post_runner::Redactor;
use s1post_socket::{Handle, Refused};
use s1post_store::WebSocketDoc;
use tokio::{runtime, sync::Notify, task::JoinHandle};

use super::{SocketHeartbeat, SocketState, SocketView};
use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    live::{Log, NewMessage, Side},
    space::lock,
};

/// Số phiên nối cùng lúc trong một workspace.
const MOST: usize = 20;
/// Đã xin ngắt mà phiên chưa dừng trong chừng này thì thôi đợi.
const STOPPING: Duration = Duration::from_secs(6);
/// Server ping dồn thì cửa sổ chỉ cần biết chừng này một lần.
const HEARD: Duration = Duration::from_secs(1);
/// Chung cho mọi phiên, vì phiên nối lại thay chỗ phiên cũ dưới cùng một tên.
static STEP: AtomicU64 = AtomicU64::new(0);

/// Kết nối đang mở của một phiên.
#[derive(Clone)]
pub(crate) struct Link {
    pub handle: Handle,
    pub url: WireUrl,
}

pub(crate) struct State {
    pub view: SocketView,
    pub link: Option<Link>,
    /// Giá trị lấy từ két mà phiên đã dùng, để còn che sau khi nối lại.
    pub vaulted: Redactor,
    /// Người dùng đã xin ngắt, với mã và lý do này.
    pub goodbye: Option<(u16, String)>,
    /// Ping đã gửi mà chưa được đáp: nội dung của nó, số dòng tin và lúc gửi.
    pings: HashMap<u64, (u64, Instant)>,
    pinged: u64,
    /// Lần cuối báo cho cửa sổ vì server ping.
    told: Option<Instant>,
    pub task: Option<JoinHandle<()>>,
    /// Đã bị bỏ, không báo gì cho cửa sổ nữa.
    forgotten: bool,
}

pub(crate) struct Session {
    pub(super) name: String,
    pub(super) log: Log,
    pub(super) state: Mutex<State>,
    /// Gửi từng tin một, để tin ra đúng thứ tự và bộ che không bị ghi đè.
    pub(super) sending: tokio::sync::Mutex<()>,
    /// Đánh thức lúc đang nối hay đang đợi mà người dùng thôi.
    pub(super) given_up: Notify,
    pub(super) retry: Notify,
    runtime: runtime::Handle,
}

impl Session {
    fn new(name: &str, doc: WebSocketDoc, log: Log) -> Self {
        let view = SocketView {
            session: name.to_owned(),
            doc,
            state: SocketState::Connecting,
            protocol: None,
            since: None,
            url: None,
            report: None,
            retry: None,
            closed: None,
            heartbeat: SocketHeartbeat::default(),
            step: STEP.load(Ordering::Relaxed),
        };
        Self {
            name: name.to_owned(),
            log,
            state: Mutex::new(State {
                view,
                link: None,
                vaulted: Redactor::default(),
                goodbye: None,
                pings: HashMap::new(),
                pinged: 0,
                told: None,
                task: None,
                forgotten: false,
            }),
            sending: tokio::sync::Mutex::default(),
            given_up: Notify::new(),
            retry: Notify::new(),
            runtime: runtime::Handle::current(),
        }
    }

    pub fn view(&self) -> SocketView {
        let state = lock(&self.state);
        let view = &state.view;
        SocketView {
            session: view.session.clone(),
            doc: view.doc.clone(),
            protocol: view.protocol.clone(),
            url: view.url.clone(),
            report: view.report.clone(),
            retry: view.retry.clone(),
            closed: view.closed.clone(),
            ..*view
        }
    }

    /// Phiên này bị thay hay bị bỏ: từ giờ không báo gì cho cửa sổ nữa.
    pub fn silence(&self) {
        lock(&self.state).forgotten = true;
    }

    pub fn is_live(&self) -> bool {
        lock(&self.state).view.state != SocketState::Closed
    }

    pub fn goodbye(&self) -> Option<(u16, String)> {
        lock(&self.state).goodbye.clone()
    }

    pub fn link(&self) -> Result<Link, ApiError> {
        let link = lock(&self.state).link.clone();
        link.ok_or_else(not_connected)
    }

    pub fn vaulted(&self) -> Redactor {
        lock(&self.state).vaulted.clone()
    }

    /// Che thêm những giá trị này ở mọi tin của phiên.
    pub fn protect(&self, vaulted: Redactor) {
        self.log.protect(vaulted.clone());
        lock(&self.state).vaulted = vaulted;
    }

    pub fn tell(&self, ctx: &Ctx) {
        let mut state = lock(&self.state);
        if state.forgotten {
            return;
        }
        state.view.step = STEP.fetch_add(1, Ordering::Relaxed) + 1;
        ctx.emit(AppEvent::SocketChanged {
            session: self.name.clone(),
            state: state.view.state,
            retry: state.view.retry.clone(),
            closed: state.view.closed.clone(),
            heartbeat: state.view.heartbeat,
            step: state.view.step,
        });
    }

    /// Dòng nói về chính kết nối.
    pub fn note(&self, text: impl Into<String>) {
        let data = Bytes::from(text.into());
        self.log
            .push(NewMessage::new(Side::Other, PayloadKind::Text, data));
    }

    pub fn heard_ping(&self, ctx: &Ctx, at: i64) {
        let due = {
            let mut state = lock(&self.state);
            state.view.heartbeat.pings += 1;
            state.view.heartbeat.last = Some(at);
            let due = state.told.is_none_or(|told| told.elapsed() >= HEARD);
            if due {
                state.told = Some(Instant::now());
            }
            due
        };
        if due {
            self.tell(ctx);
        }
    }

    pub async fn ping(&self) -> Result<(), ApiError> {
        let link = self.link()?;
        let number = {
            let mut state = lock(&self.state);
            state.pinged += 1;
            state.pinged
        };
        let mut row = NewMessage::new(Side::Other, PayloadKind::Text, "Ping");
        row.state = "waiting for the server's reply".into();
        let seq = self.log.push(row);
        lock(&self.state)
            .pings
            .insert(number, (seq, Instant::now()));
        let data = Bytes::copy_from_slice(&number.to_be_bytes());
        let sent = link.handle.ping(data).await;
        sent.map_err(|_| not_connected())
    }

    /// `false` khi pong này không đáp ping nào của app.
    pub fn answered(&self, data: &[u8]) -> bool {
        let Ok(number) = data.try_into().map(u64::from_be_bytes) else {
            return false;
        };
        let Some((seq, sent)) = lock(&self.state).pings.remove(&number) else {
            return false;
        };
        let millis = sent.elapsed().as_millis();
        self.log
            .mark(seq, &format!("the server replied after {millis} ms"));
        true
    }

    /// Kết nối đã đứt thì ping còn chờ sẽ không bao giờ được đáp.
    pub fn drop_pings(&self) {
        let pings = mem::take(&mut lock(&self.state).pings);
        for (seq, _) in pings.into_values() {
            self.log.mark(seq, "the server did not reply");
        }
    }

    /// Ngắt kết nối đang mở, hoặc thôi nối.
    pub async fn stop(&self, code: u16, reason: String) -> Result<(), ApiError> {
        let link = {
            let mut state = lock(&self.state);
            if state.view.state == SocketState::Closed {
                return Ok(());
            }
            state.goodbye = Some((code, reason.clone()));
            state.link.clone()
        };
        let Some(link) = link else {
            self.given_up.notify_one();
            return Ok(());
        };
        match link.handle.close(code, reason).await {
            Ok(()) | Err(Refused::Gone(_)) => Ok(()),
            Err(error) => {
                lock(&self.state).goodbye = None;
                Err(ApiError::invalid(error.to_string()))
            }
        }
    }

    pub fn retry_now(&self) {
        if lock(&self.state).view.state == SocketState::Waiting {
            self.retry.notify_one();
        }
    }

    /// Ngắt rồi đợi phiên dừng hẳn.
    pub async fn end(&self) {
        let _ = self.stop(1000, String::new()).await;
        self.stopped().await;
    }

    /// Đợi phiên đã xin ngắt dừng hẳn.
    pub async fn stopped(&self) {
        let task = lock(&self.state).task.take();
        if let Some(task) = task {
            let _ = tokio::time::timeout(STOPPING, task).await;
        }
    }
}

pub(super) fn not_connected() -> ApiError {
    ApiError::refused("not connected")
}

/// Mọi phiên của một workspace, tra theo tên.
#[derive(Default)]
pub(crate) struct Sessions(Mutex<HashMap<String, Arc<Session>>>);

impl Sessions {
    pub fn get(&self, name: &str) -> Option<Arc<Session>> {
        lock(&self.0).get(name).cloned()
    }

    pub fn open(&self, name: &str) -> Result<Arc<Session>, ApiError> {
        self.get(name).ok_or_else(not_connected)
    }

    /// Đặt phiên mới vào chỗ `name`, trả về cả phiên cũ ở đó, lúc này đã thôi báo tin.
    pub(super) fn claim(
        &self,
        name: &str,
        doc: WebSocketDoc,
        log: Log,
    ) -> Result<(Arc<Session>, Option<Arc<Session>>), ApiError> {
        let mut sessions = lock(&self.0);
        let others = sessions.values().filter(|session| session.name != name);
        if others.filter(|session| session.is_live()).count() >= MOST {
            return Err(ApiError::refused(format!(
                "{MOST} connections are open. Disconnect some, then connect again"
            )));
        }
        let session = Arc::new(Session::new(name, doc, log));
        let old = sessions.insert(name.to_owned(), session.clone());
        if let Some(old) = &old {
            old.silence();
        }
        Ok((session, old))
    }

    pub fn forget(&self, session: &Arc<Session>) {
        session.silence();
        let mut sessions = lock(&self.0);
        let same = sessions.get(&session.name);
        if same.is_some_and(|same| Arc::ptr_eq(same, session)) {
            sessions.remove(&session.name);
        }
    }

    pub fn views(&self) -> Vec<SocketView> {
        lock(&self.0)
            .values()
            .map(|session| session.view())
            .collect()
    }

    /// Workspace đóng: chào mọi server rằng app đi đây.
    pub fn close_all(&self) {
        const GOING_AWAY: u16 = 1001;
        let sessions: Vec<_> = lock(&self.0).drain().map(|(_, session)| session).collect();
        for session in sessions {
            session.silence();
            let runtime = session.runtime.clone();
            runtime.spawn(async move { session.stop(GOING_AWAY, String::new()).await });
        }
    }
}

//! Sessions held for a workspace.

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

/// Sessions connected at once in one workspace.
const MOST: usize = 20;
/// Asked to disconnect and not stopped within this, stop waiting.
const STOPPING: Duration = Duration::from_secs(6);
/// With a ping flood the window only needs to know this often.
const HEARD: Duration = Duration::from_secs(1);
/// Shared by every session, since a reconnect replaces the old session under one name.
static STEP: AtomicU64 = AtomicU64::new(0);

/// A session's open connection.
#[derive(Clone)]
pub(crate) struct Link {
    pub handle: Handle,
    pub url: WireUrl,
}

pub(crate) struct State {
    pub view: SocketView,
    pub link: Option<Link>,
    /// Vault values the session used, to keep masking after reconnecting.
    pub vaulted: Redactor,
    /// The user asked to disconnect, with this code and reason.
    pub goodbye: Option<(u16, String)>,
    /// A sent ping not yet answered: content, message row and send time.
    pings: HashMap<u64, (u64, Instant)>,
    pinged: u64,
    /// Last time the window was told about server pings.
    told: Option<Instant>,
    pub task: Option<JoinHandle<()>>,
    /// Dropped; tells no window anything more.
    forgotten: bool,
}

pub(crate) struct Session {
    pub(super) name: String,
    pub(super) log: Log,
    pub(super) state: Mutex<State>,
    /// One message at a time, so they go out in order and the masker is not overwritten.
    pub(super) sending: tokio::sync::Mutex<()>,
    /// Wakes a connect or wait the user abandoned.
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

    /// This session is replaced or dropped: tell no window anything from now.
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

    /// Also masks these values in every message of the session.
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

    /// A row about the connection itself.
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

    /// `false` when this pong answers no ping of the app's.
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

    /// A dropped connection will never answer pending pings.
    pub fn drop_pings(&self) {
        let pings = mem::take(&mut lock(&self.state).pings);
        for (seq, _) in pings.into_values() {
            self.log.mark(seq, "the server did not reply");
        }
    }

    /// Closes the open connection, or stops connecting.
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

    /// Disconnects and waits for the session to stop.
    pub async fn end(&self) {
        let _ = self.stop(1000, String::new()).await;
        self.stopped().await;
    }

    /// Waits for a session asked to disconnect to stop.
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

/// Every session of a workspace, by name.
#[derive(Default)]
pub(crate) struct Sessions(Mutex<HashMap<String, Arc<Session>>>);

impl Sessions {
    pub fn get(&self, name: &str) -> Option<Arc<Session>> {
        lock(&self.0).get(name).cloned()
    }

    pub fn open(&self, name: &str) -> Result<Arc<Session>, ApiError> {
        self.get(name).ok_or_else(not_connected)
    }

    /// Puts a new session at `name` and returns the old one, which has stopped reporting.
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

    /// The workspace closes: say goodbye to every server.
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

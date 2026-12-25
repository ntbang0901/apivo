//! Trạng thái của một lần chạy, dùng chung giữa vòng lặp sự kiện và các hàm mà JavaScript gọi ra.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::{Arc, mpsc::Sender},
    time::Duration,
};

use bytes::Bytes;
use tokio::{runtime::Handle, task::JoinSet};

use crate::{
    CookieView, DynamicVariables, Host, HostError, SendReply, TestResult, TestStatus,
    control::Control,
    memory::Budget,
    timers::Timers,
    wire::{self, CookiePayload, RunPayload, VaultPayload},
};

/// Tin gửi tới vòng lặp sự kiện từ luồng khác.
pub(crate) enum Message {
    Reply {
        id: u32,
        reply: Result<Reply, HostError>,
    },
    /// Chỉ để đánh thức vòng lặp. Lý do dừng nằm trong [`Control`].
    Cancel,
}

pub(crate) enum Reply {
    Response(Option<Box<SendReply>>),
    Cookies(Vec<CookieView>),
    Vault(Option<String>),
}

/// Body còn được giữ ngoài tầm của QuickJS. Nó không biết chúng nặng bao nhiêu nên không tự dọn sớm.
const MIN_HELD_BYTES: usize = 64 * 1024 * 1024;

pub(crate) struct Session {
    pub host: Arc<dyn Host>,
    pub control: Arc<Control>,
    pub memory: Rc<Budget>,
    pub dynamic: DynamicVariables,
    pub timers: RefCell<Timers>,
    pub tests: RefCell<Vec<TestResult>>,
    bodies: RefCell<Bodies>,
    runtime: Handle,
    sender: Sender<Message>,
    /// Bỏ cái này thì mọi việc đang nhờ bên ngoài làm cũng dừng theo.
    tasks: RefCell<JoinSet<()>>,
    calls: Cell<u32>,
    pending: Cell<u32>,
}

impl Session {
    pub(crate) fn new(
        host: Arc<dyn Host>,
        control: Arc<Control>,
        dynamic: DynamicVariables,
        runtime: Handle,
        sender: Sender<Message>,
    ) -> Self {
        Self {
            host,
            control,
            memory: Rc::default(),
            dynamic,
            timers: RefCell::default(),
            tests: RefCell::default(),
            bodies: RefCell::default(),
            runtime,
            sender,
            tasks: RefCell::default(),
            calls: Cell::new(0),
            pending: Cell::new(0),
        }
    }

    pub(crate) fn keep_body(&self, body: Bytes) -> u32 {
        let mut bodies = self.bodies.borrow_mut();
        bodies.next += 1;
        bodies.size += body.len();
        let id = bodies.next;
        bodies.kept.insert(id, body);
        id
    }

    pub(crate) fn body(&self, id: u32) -> Bytes {
        self.bodies
            .borrow()
            .kept
            .get(&id)
            .cloned()
            .unwrap_or_default()
    }

    /// Gọi khi JavaScript không còn response nào dùng body này.
    pub(crate) fn drop_body(&self, id: u32) {
        let mut bodies = self.bodies.borrow_mut();
        if let Some(body) = bodies.kept.remove(&id) {
            bodies.size -= body.len();
        }
    }

    /// Tới lúc phải nhờ QuickJS dọn các response đã bỏ, để body của chúng được trả lại.
    pub(crate) fn holds_too_much(&self) -> bool {
        let bodies = self.bodies.borrow();
        bodies.size > bodies.allowed.max(MIN_HELD_BYTES)
    }

    /// Phần còn lại sau khi dọn là thứ script đang dùng thật, nên lần dọn sau chờ tới khi nó tăng gấp đôi.
    pub(crate) fn allow_more_bodies(&self) {
        let mut bodies = self.bodies.borrow_mut();
        bodies.allowed = bodies.size.saturating_mul(2);
    }

    pub(crate) fn has_pending_call(&self) -> bool {
        self.pending.get() > 0
    }

    pub(crate) fn start_timer(&self, id: u32, wait_ms: f64, may_run_forever: bool) {
        let wait = Duration::try_from_secs_f64(wait_ms / 1000.0).unwrap_or_default();
        self.timers.borrow_mut().start(id, wait, may_run_forever);
    }

    pub(crate) fn add_test(&self, index: u32, name: String, status: TestStatus) {
        let result = TestResult {
            name,
            index,
            status,
        };
        self.host.test(&result);
        self.tests.borrow_mut().push(result);
    }

    /// Bắt đầu một việc bên ngoài. Kết quả về sau qua [`Message::Reply`] mang cùng số này.
    pub(crate) fn call(&self, kind: &str, payload: &str) -> serde_json::Result<u32> {
        let call = Call::parse(kind, payload)?;
        let id = self.calls.get();
        self.calls.set(id + 1);
        self.pending.set(self.pending.get() + 1);
        let host = Arc::clone(&self.host);
        let answer = Answer {
            id,
            sender: self.sender.clone(),
            reply: None,
        };
        self.tasks.borrow_mut().spawn_on(
            async move { answer.give(call.run(&*host).await) },
            &self.runtime,
        );
        Ok(id)
    }

    /// Kết quả ở dạng mà JavaScript nhận: có thành công không, và JSON.
    pub(crate) fn accept(&self, reply: Result<Reply, HostError>) -> (bool, String) {
        self.pending.set(self.pending.get().saturating_sub(1));
        match reply {
            Err(error) => (false, wire::host_error(&error)),
            Ok(Reply::Response(None)) => (true, "null".into()),
            Ok(Reply::Response(Some(reply))) => {
                let body = self.keep_body(reply.response.body.clone());
                (true, wire::reply(&reply.response, &reply.cookies, body))
            }
            Ok(Reply::Cookies(cookies)) => (true, serde_json::json!(cookies).to_string()),
            Ok(Reply::Vault(value)) => (true, serde_json::json!(value).to_string()),
        }
    }
}

#[derive(Default)]
struct Bodies {
    kept: HashMap<u32, Bytes>,
    next: u32,
    /// Tổng số byte đang giữ.
    size: usize,
    allowed: usize,
}

/// Luôn gửi trả lời khi bị bỏ, nên việc bên ngoài có panic thì script vẫn được báo thay vì chờ mãi.
struct Answer {
    id: u32,
    sender: Sender<Message>,
    reply: Option<Result<Reply, HostError>>,
}

impl Answer {
    fn give(mut self, reply: Result<Reply, HostError>) {
        self.reply = Some(reply);
    }
}

impl Drop for Answer {
    fn drop(&mut self) {
        let reply = self.reply.take().unwrap_or_else(|| {
            Err(HostError {
                code: None,
                message: "việc bên ngoài script bị dừng giữa chừng".into(),
            })
        });
        // Vòng lặp đã kết thúc thì không còn ai cần kết quả.
        let _ = self.sender.send(Message::Reply { id: self.id, reply });
    }
}

enum Call {
    Send(serde_json::Value),
    Run(RunPayload),
    Cookies(CookiePayload),
    Vault(VaultPayload),
}

impl Call {
    fn parse(kind: &str, payload: &str) -> serde_json::Result<Self> {
        Ok(match kind {
            "send" => Self::Send(wire::parse(payload)?),
            "run" => Self::Run(wire::parse(payload)?),
            "cookies" => Self::Cookies(wire::parse(payload)?),
            _ => Self::Vault(wire::parse(payload)?),
        })
    }

    async fn run(self, host: &dyn Host) -> Result<Reply, HostError> {
        Ok(match self {
            Self::Send(request) => {
                Reply::Response(Some(Box::new(host.send_request(request).await?)))
            }
            Self::Run(RunPayload { request, variables }) => {
                Reply::Response(host.run_request(request, variables).await?.map(Box::new))
            }
            Self::Cookies(call) => Reply::Cookies(host.cookies(call.into()).await?),
            Self::Vault(call) => Reply::Vault(host.vault(call.into()).await?),
        })
    }
}

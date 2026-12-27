//! Trạng thái của một script, dùng chung giữa vòng lặp sự kiện và các hàm mà JavaScript gọi ra.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{Arc, mpsc::Sender},
    time::Duration,
};

use bytes::Bytes;
use s1post_core::{Scopes, value_in_request};
use serde_json::{Value, json};
use tokio::{runtime::Handle, task::JoinSet};

use crate::{
    CookieView, DatasetAsked, DatasetCall, DatasetQuery, Host, HostError, Phase, RunCall,
    SendReply, TestResult,
    control::Control,
    timers::Timers,
    wire::{self, ChangedScopes, CookiePayload, DatasetPayload, RunPayload, VaultPayload},
    worker::{Answered, Job, Message, Shared},
};

pub(crate) enum Reply {
    Response(Box<SendReply>),
    Run {
        reply: Result<Option<Box<SendReply>>, HostError>,
        /// Request con có thể đã đổi biến cả khi nó hỏng.
        changes: ChangedScopes,
    },
    Cookies(Vec<CookieView>),
    Vault(Option<String>),
    Mock(Value, Option<Bytes>),
    Dataset(Value),
}

pub(crate) struct Session {
    /// Số thứ tự của script trong môi trường.
    pub id: u32,
    pub shared: Rc<Shared>,
    /// Biến ở phía Rust. Script chỉ gửi về những biến nó đã đổi, nên biến khác còn nguyên từng chữ số.
    scopes: RefCell<Scopes>,
    pub host: Arc<dyn Host>,
    pub control: Arc<Control>,
    pub timers: RefCell<Timers>,
    runtime: Handle,
    sender: Sender<Message>,
    /// Bỏ cái này thì mọi việc đang nhờ bên ngoài làm cũng dừng theo.
    tasks: RefCell<JoinSet<()>>,
    calls: Cell<u32>,
    pending: Cell<u32>,
    is_closed: Cell<bool>,
    is_mock: bool,
}

impl Session {
    pub(crate) fn new(id: u32, shared: &Rc<Shared>, job: &Job) -> Self {
        Self {
            id,
            shared: Rc::clone(shared),
            scopes: RefCell::new(job.script.context.scopes.clone()),
            host: Arc::clone(&job.host),
            control: Arc::clone(&job.control),
            timers: RefCell::default(),
            runtime: job.runtime.clone(),
            sender: job.sender.clone(),
            tasks: RefCell::default(),
            calls: Cell::new(0),
            pending: Cell::new(0),
            is_closed: Cell::new(false),
            is_mock: job.script.phase == Phase::Mock,
        }
    }

    /// Script đã xong. Phần mã còn sót lại của nó không in và không chấm test được nữa.
    pub(crate) fn close(&self) {
        self.is_closed.set(true);
    }

    /// Dừng mọi việc đang nhờ bên ngoài làm.
    pub(crate) fn drop_calls(&self) {
        self.tasks.replace(JoinSet::new());
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.is_closed.get()
    }

    pub(crate) fn has_pending_call(&self) -> bool {
        self.pending.get() > 0
    }

    pub(crate) fn start_timer(&self, id: u32, wait_ms: f64, may_run_forever: bool) {
        let wait = Duration::try_from_secs_f64(wait_ms / 1000.0).unwrap_or_default();
        self.timers.borrow_mut().start(id, wait, may_run_forever);
    }

    pub(crate) fn add_test(&self, place: u32, result: TestResult) {
        if !self.is_closed() {
            self.host.test(&result);
            // Mock chạy mãi nên không gom kết quả lại.
            if !self.is_mock {
                self.control.add_test(place, result);
            }
        }
    }

    /// Chữ sẽ được ghép vào request của một biến mà script chưa đổi. `None` khi không có biến này.
    pub(crate) fn text_of(&self, scope: &str, key: &str) -> Option<String> {
        let scopes = self.scopes.borrow();
        let scope = match scope {
            "local" => &scopes.local,
            "data" => &scopes.data,
            "environment" => &scopes.environment,
            "collection" => &scopes.collection,
            _ => &scopes.globals,
        };
        scope.get(key).map(value_in_request)
    }

    /// Lấy ra các biến sau khi áp những gì script đã đổi.
    pub(crate) fn take_scopes(&self, changes: ChangedScopes) -> Scopes {
        let mut scopes = self.scopes.take();
        changes.apply(&mut scopes);
        scopes
    }

    /// Bắt đầu một việc bên ngoài. Kết quả về sau qua [`Message::Reply`] mang cùng số này.
    pub(crate) fn call(&self, kind: &str, payload: &str) -> serde_json::Result<u32> {
        let call = Call::parse(kind, payload, &mut self.scopes.borrow_mut())?;
        let id = self.calls.get();
        self.calls.set(id + 1);
        self.pending.set(self.pending.get() + 1);
        let host = Arc::clone(&self.host);
        let answer = Answer {
            script: self.id,
            id,
            sender: self.sender.clone(),
            reply: None,
        };
        let mut tasks = self.tasks.borrow_mut();
        // Code của mock gọi ra hàng vạn lần trong một script, nên việc đã xong phải được dọn.
        while tasks.try_join_next().is_some() {}
        tasks.spawn_on(
            async move { answer.give(call.run(&*host).await) },
            &self.runtime,
        );
        Ok(id)
    }

    /// Kết quả ở dạng mà JavaScript nhận: có thành công không, và JSON.
    pub(crate) fn accept(&self, reply: Result<Reply, HostError>) -> (bool, String) {
        self.pending.set(self.pending.get().saturating_sub(1));
        let (is_ok, value) = match reply {
            Err(error) => (false, wire::host_error(&error)),
            Ok(Reply::Response(reply)) => (true, self.show(&reply)),
            Ok(Reply::Run { reply, changes }) => {
                let error = reply.as_ref().err().map(wire::host_error);
                let reply = reply.ok().flatten().map(|reply| self.show(&reply));
                let shown = json!({ "reply": reply, "error": error, "changes": changes });
                changes.apply(&mut self.scopes.borrow_mut());
                (true, shown)
            }
            Ok(Reply::Cookies(cookies)) => (true, json!(cookies)),
            Ok(Reply::Vault(value)) => (true, json!(value)),
            Ok(Reply::Mock(value, bytes)) => {
                let size = bytes.as_ref().map_or(0, Bytes::len);
                let body = bytes.map(|bytes| self.shared.keep_body(bytes));
                (true, json!({ "value": value, "body": body, "size": size }))
            }
            Ok(Reply::Dataset(value)) => (true, value),
        };
        (is_ok, value.to_string())
    }

    /// Như [`Self::accept`], khi script không còn nhận trả lời.
    pub(crate) fn accept_quietly(&self, reply: Result<Reply, HostError>) {
        self.pending.set(self.pending.get().saturating_sub(1));
        if let Ok(Reply::Run { changes, .. }) = reply {
            changes.apply(&mut self.scopes.borrow_mut());
        }
    }

    fn show(&self, reply: &SendReply) -> Value {
        let body = self.shared.keep_body(reply.response.body.clone());
        wire::reply(&reply.response, &reply.cookies, body)
    }
}

/// Luôn gửi trả lời khi bị bỏ, nên việc bên ngoài có panic thì script vẫn được báo thay vì chờ mãi.
struct Answer {
    script: u32,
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
                ..HostError::default()
            })
        });
        // Vòng lặp đã kết thúc thì không còn ai cần kết quả.
        let _ = self.sender.send(Message::Reply(Box::new(Answered {
            script: self.script,
            id: self.id,
            reply,
        })));
    }
}

enum Call {
    Send(Value),
    Run(Box<RunCall>),
    Cookies(CookiePayload),
    Vault(VaultPayload),
    Mock,
    Dataset(DatasetCall),
}

impl Call {
    fn parse(kind: &str, payload: &str, scopes: &mut Scopes) -> serde_json::Result<Self> {
        Ok(match kind {
            "send" => Self::Send(wire::parse(payload)?),
            "run" => {
                let payload: RunPayload = wire::parse(payload)?;
                payload.scopes.apply(scopes);
                Self::Run(Box::new(RunCall {
                    name_or_id: payload.request,
                    variables: payload.variables,
                    scopes: scopes.clone(),
                }))
            }
            "cookies" => Self::Cookies(wire::parse(payload)?),
            "mock" => Self::Mock,
            "dataset" => Self::Dataset(dataset_call(wire::parse(payload)?, scopes)),
            _ => Self::Vault(wire::parse(payload)?),
        })
    }

    async fn run(self, host: &dyn Host) -> Result<Reply, HostError> {
        Ok(match self {
            Self::Send(request) => Reply::Response(Box::new(host.send_request(request).await?)),
            Self::Run(call) => {
                let before = call.scopes.clone();
                let after = host.run_request(*call).await;
                Reply::Run {
                    changes: ChangedScopes::between(&before, &after.scopes),
                    reply: after.reply.map(|reply| reply.map(Box::new)),
                }
            }
            Self::Cookies(call) => Reply::Cookies(host.cookies(call.into()).await?),
            Self::Vault(call) => Reply::Vault(host.vault(call.into()).await?),
            Self::Mock => {
                let (value, bytes) = host.mock_wait().await?;
                Reply::Mock(value, bytes)
            }
            Self::Dataset(call) => Reply::Dataset(host.dataset(call).await?),
        })
    }
}

fn dataset_call(payload: DatasetPayload, scopes: &mut Scopes) -> DatasetCall {
    match payload {
        DatasetPayload::Open(open) => {
            open.scopes.apply(scopes);
            DatasetCall::Open(Box::new(DatasetQuery {
                dataset: open.dataset,
                what: match open.view {
                    Some(view) => DatasetAsked::View(view),
                    None => DatasetAsked::Sql {
                        sql: open.sql,
                        source: open.source,
                    },
                },
                params: open.params,
                scopes: scopes.clone(),
            }))
        }
        DatasetPayload::Next { cursor } => DatasetCall::Next { cursor },
        DatasetPayload::Close { cursor } => DatasetCall::Close { cursor },
    }
}

//! The state of one script, shared between the event loop and the functions JavaScript calls.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{Arc, mpsc::Sender},
    time::Duration,
};

use apivo_core::{Scopes, value_in_request};
use bytes::Bytes;
use serde_json::{Value, json};
use tokio::{runtime::Handle, task::JoinSet};

use crate::{
    CookieView, DatasetAsked, DatasetCall, DatasetQuery, Host, HostError, Phase, RunCall,
    SendReply, TestResult,
    control::Control,
    timers::Timers,
    veil::{self, Veil},
    wire::{self, ChangedScopes, CookiePayload, DatasetPayload, RunPayload, VaultPayload},
    worker::{Answered, Job, Message, Shared},
};

pub(crate) enum Reply {
    Response(Box<SendReply>),
    Run {
        reply: Result<Option<Box<SendReply>>, HostError>,
        /// The child request may have changed variables even when it failed.
        changes: ChangedScopes,
    },
    Cookies(Vec<CookieView>),
    Vault(Option<String>),
    Mock(Value, Option<Bytes>),
    Dataset(Value),
}

pub(crate) struct Session {
    /// The script's sequence number in the environment.
    pub id: u32,
    pub shared: Rc<Shared>,
    /// Variables on the Rust side. The script only sends back what it changed, so other variables keep every digit.
    scopes: RefCell<Scopes>,
    veil: Option<Arc<dyn Veil>>,
    /// The variables as a covered script sees them. `scopes` keeps the real values.
    shown: Option<Scopes>,
    pub host: Arc<dyn Host>,
    pub control: Arc<Control>,
    pub timers: RefCell<Timers>,
    runtime: Handle,
    sender: Sender<Message>,
    /// Dropping this stops everything asked of the outside.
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
            veil: job.script.context.veil.clone(),
            shown: job
                .script
                .context
                .veil
                .as_deref()
                .map(|veil| veil::covered(veil, &job.script.context.scopes)),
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

    /// The script is done. Its leftover code can no longer print or record tests.
    pub(crate) fn close(&self) {
        self.is_closed.set(true);
    }

    /// Stops everything asked of the outside.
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
            // A mock runs forever, so results are not collected.
            if !self.is_mock {
                self.control.add_test(place, result);
            }
        }
    }

    /// The text that will be put into the request for a variable the script has not changed. `None` when there is no such variable.
    pub(crate) fn text_of(&self, scope: &str, key: &str) -> Option<String> {
        let real = self.scopes.borrow();
        let scopes = self.shown.as_ref().unwrap_or(&real);
        let scope = match scope {
            "local" => &scopes.local,
            "data" => &scopes.data,
            "environment" => &scopes.environment,
            "collection" => &scopes.collection,
            _ => &scopes.globals,
        };
        scope.get(key).map(value_in_request)
    }

    /// Takes out the variables after applying what the script changed.
    pub(crate) fn take_scopes(&self, changes: ChangedScopes) -> Scopes {
        let mut scopes = self.scopes.take();
        self.accepted(changes).apply(&mut scopes);
        scopes
    }

    fn accepted(&self, changes: ChangedScopes) -> ChangedScopes {
        match &self.veil {
            Some(veil) => changes.without_covered(&**veil),
            None => changes,
        }
    }

    /// Starts something outside. The result comes back later as [`Message::Reply`] with the same number.
    pub(crate) fn call(&self, kind: &str, payload: &str) -> serde_json::Result<u32> {
        let veil = self.veil.as_deref();
        let call = Call::parse(kind, payload, &mut self.scopes.borrow_mut(), veil)?;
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
        // Mock code calls out tens of thousands of times in one script, so finished work has to be cleared.
        while tasks.try_join_next().is_some() {}
        tasks.spawn_on(
            async move { answer.give(call.run(&*host).await) },
            &self.runtime,
        );
        Ok(id)
    }

    /// The result in the form JavaScript receives: success or not, and JSON.
    pub(crate) fn accept(&self, reply: Result<Reply, HostError>) -> (bool, String) {
        self.pending.set(self.pending.get().saturating_sub(1));
        let (is_ok, value) = match reply {
            Err(error) => (false, wire::host_error(&error)),
            Ok(Reply::Response(reply)) => (true, self.show(&reply)),
            Ok(Reply::Run { reply, changes }) => {
                let error = reply.as_ref().err().map(wire::host_error);
                let reply = reply.ok().flatten().map(|reply| self.show(&reply));
                let shown = match &self.veil {
                    Some(veil) => json!({
                        "reply": reply, "error": error, "changes": changes.hidden(&**veil)
                    }),
                    None => json!({ "reply": reply, "error": error, "changes": changes }),
                };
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

    /// Like [`Self::accept`], when the script no longer takes answers.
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

/// Always sends an answer when dropped, so a panic outside still tells the script instead of leaving it waiting.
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
                message: "the work outside the script was interrupted".into(),
                ..HostError::default()
            })
        });
        // With the loop over, nobody needs the result.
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
    fn parse(
        kind: &str,
        payload: &str,
        scopes: &mut Scopes,
        veil: Option<&dyn Veil>,
    ) -> serde_json::Result<Self> {
        let accept = |changes: ChangedScopes| match veil {
            Some(veil) => changes.without_covered(veil),
            None => changes,
        };
        Ok(match kind {
            "send" => Self::Send(wire::parse(payload)?),
            "run" => {
                let payload: RunPayload = wire::parse(payload)?;
                accept(payload.scopes).apply(scopes);
                Self::Run(Box::new(RunCall {
                    name_or_id: payload.request,
                    variables: payload.variables,
                    scopes: scopes.clone(),
                }))
            }
            "cookies" => Self::Cookies(wire::parse(payload)?),
            "mock" => Self::Mock,
            "dataset" => {
                let mut payload: DatasetPayload = wire::parse(payload)?;
                if let DatasetPayload::Open(open) = &mut payload {
                    open.scopes = accept(std::mem::take(&mut open.scopes));
                }
                Self::Dataset(dataset_call(payload, scopes))
            }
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

//! One connection to one agent. Everything it sends arrives on one channel in the order sent, so an
//! answer never overtakes the updates that came before it.

use std::{
    io,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use agent_client_protocol_schema::v1 as acp;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncRead, AsyncWrite, AsyncWriteExt},
    sync::mpsc,
};

use crate::{
    Closed, PROTOCOL,
    process::{Launch, Process},
    update::{self, Modes, Permission, Setting, Update},
    wire::{Line, Lines},
};

/// Room for this many messages before the reader waits, so a slow consumer slows the agent down
/// instead of filling memory.
const BUFFERED: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
}

impl RpcError {
    /// The agent says it is not signed in.
    pub fn needs_sign_in(&self) -> bool {
        self.code == -32000
    }

    /// The agent does not have the session it was asked to open again.
    pub fn is_unknown_session(&self) -> bool {
        self.code == -32002
    }
}

#[derive(Debug)]
pub enum Incoming {
    Answered {
        id: u64,
        result: Result<Value, RpcError>,
    },
    Update {
        session: String,
        update: Update,
    },
    /// Must be answered with [`Client::answer`].
    Permission {
        request: Value,
        session: String,
        permission: Box<Permission>,
    },
    /// Dropped because it was not understood; said here for the log.
    Ignored(String),
    /// Nothing more will come.
    Closed(Closed),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    /// A closed session can be opened again, with its history replayed.
    pub load: bool,
    /// A closed session can be opened again without replaying.
    pub resume: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    pub id: String,
    pub modes: Option<Modes>,
    pub settings: Vec<Setting>,
}

/// The MCP server a session is given, run by the agent over stdio.
#[derive(Clone, Debug)]
pub struct McpServer {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

impl McpServer {
    fn json(&self) -> Value {
        let env: Vec<Value> = self
            .env
            .iter()
            .map(|(name, value)| json!({ "name": name, "value": value }))
            .collect();
        json!({ "name": self.name, "command": self.command, "args": self.args, "env": env })
    }
}

#[derive(Debug)]
pub enum CallError {
    /// The agent answered with an error.
    Refused(RpcError),
    /// No answer in time.
    Silent,
    Closed(Closed),
    /// It speaks another version of the protocol.
    Version(u64),
    /// The answer did not have the expected shape.
    Odd(String),
}

pub struct Client {
    /// Dropping the last sender closes the agent's input.
    lines: Mutex<Option<mpsc::UnboundedSender<String>>>,
    next: AtomicU64,
    /// Set while a conversation is replayed, which may arrive as fast as it likes.
    replaying: Arc<AtomicBool>,
    process: Option<Process>,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Client {
    /// Starts the agent. Needs a Tokio runtime.
    pub fn start(launch: &Launch) -> io::Result<(Self, mpsc::Receiver<Incoming>)> {
        let (process, output, input) = Process::start(launch)?;
        let (mut client, incoming) = Self::over(output, input);
        client.process = Some(process);
        Ok((client, incoming))
    }

    /// Speaks over any pair of pipes.
    pub fn over(
        output: impl AsyncRead + Unpin + Send + 'static,
        mut input: impl AsyncWrite + Unpin + Send + 'static,
    ) -> (Self, mpsc::Receiver<Incoming>) {
        let (lines, mut to_write) = mpsc::unbounded_channel::<String>();
        tokio::spawn(async move {
            while let Some(line) = to_write.recv().await {
                if input.write_all(line.as_bytes()).await.is_err() || input.flush().await.is_err() {
                    break;
                }
            }
        });
        let (sender, incoming) = mpsc::channel(BUFFERED);
        let replaying = Arc::new(AtomicBool::new(false));
        tokio::spawn(read(output, sender, replaying.clone(), lines.downgrade()));
        let client = Self {
            lines: Mutex::new(Some(lines)),
            next: AtomicU64::new(0),
            replaying,
            process: None,
        };
        (client, incoming)
    }

    pub fn process(&self) -> Option<&Process> {
        self.process.as_ref()
    }

    /// Closes the agent's input, its cue to leave.
    pub fn close(&self) {
        lock(&self.lines).take();
    }

    fn put(&self, mut message: Value) {
        message["jsonrpc"] = "2.0".into();
        if let Some(lines) = lock(&self.lines).as_ref() {
            // A closed agent is reported by the reader.
            let _ = lines.send(format!("{message}\n"));
        }
    }

    /// The answer arrives as [`Incoming::Answered`] with the number returned.
    pub fn request(&self, method: &str, params: Value) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        self.put(json!({ "id": id, "method": method, "params": params }));
        id
    }

    pub fn notify(&self, method: &str, params: Value) {
        self.put(json!({ "method": method, "params": params }));
    }

    /// Sends a request and waits for its answer. Whatever else arrives meanwhile goes to
    /// `meanwhile`, in order.
    pub async fn call(
        &self,
        incoming: &mut mpsc::Receiver<Incoming>,
        method: &str,
        params: Value,
        patience: Duration,
        mut meanwhile: impl FnMut(Incoming),
    ) -> Result<Value, CallError> {
        let id = self.request(method, params);
        let answer = async {
            loop {
                match incoming.recv().await {
                    Some(Incoming::Answered { id: of, result }) if of == id => {
                        return result.map_err(CallError::Refused);
                    }
                    Some(Incoming::Closed(why)) => return Err(CallError::Closed(why)),
                    Some(other) => meanwhile(other),
                    None => return Err(CallError::Closed(Closed::Exited)),
                }
            }
        };
        tokio::time::timeout(patience, answer)
            .await
            .unwrap_or(Err(CallError::Silent))
    }

    pub async fn initialize(
        &self,
        incoming: &mut mpsc::Receiver<Incoming>,
        version: &str,
        patience: Duration,
    ) -> Result<Capabilities, CallError> {
        // No `fs` and no `terminal`: the agent reads and runs with its own rights, never through here.
        let params = json!({
            "protocolVersion": PROTOCOL,
            "clientCapabilities": {},
            "clientInfo": { "name": "apivo", "version": version },
        });
        let told = self
            .call(incoming, "initialize", params, patience, drop)
            .await?;
        let spoken = told["protocolVersion"].as_u64().unwrap_or_default();
        if spoken != u64::from(PROTOCOL) {
            return Err(CallError::Version(spoken));
        }
        let can = &told["agentCapabilities"];
        Ok(Capabilities {
            load: can["loadSession"] == true,
            resume: can["sessionCapabilities"]["resume"].is_object(),
        })
    }

    /// Opens a new session in `cwd`.
    pub async fn new_session(
        &self,
        incoming: &mut mpsc::Receiver<Incoming>,
        cwd: &str,
        server: &McpServer,
        patience: Duration,
        meanwhile: impl FnMut(Incoming),
    ) -> Result<Session, CallError> {
        let params = json!({ "cwd": cwd, "mcpServers": [server.json()] });
        let told = self
            .call(incoming, "session/new", params, patience, meanwhile)
            .await?;
        let id = told["sessionId"]
            .as_str()
            .ok_or_else(|| CallError::Odd("the session has no id".into()))?
            .to_owned();
        Ok(session(id, told))
    }

    /// Opens a session an earlier process made. With `replay` the agent sends its history again,
    /// which is passed to `meanwhile`.
    #[allow(clippy::too_many_arguments)]
    pub async fn reopen_session(
        &self,
        incoming: &mut mpsc::Receiver<Incoming>,
        id: &str,
        replay: bool,
        cwd: &str,
        server: &McpServer,
        patience: Duration,
        meanwhile: impl FnMut(Incoming),
    ) -> Result<Session, CallError> {
        let method = match replay {
            true => "session/load",
            false => "session/resume",
        };
        let params = json!({ "sessionId": id, "cwd": cwd, "mcpServers": [server.json()] });
        self.replaying.store(replay, Ordering::Relaxed);
        let told = self
            .call(incoming, method, params, patience, meanwhile)
            .await;
        self.replaying.store(false, Ordering::Relaxed);
        Ok(session(id.to_owned(), told?))
    }

    /// The answer, with its `stopReason`, arrives when the turn ends.
    pub fn prompt(&self, session: &str, text: &str) -> u64 {
        let prompt = json!([{ "type": "text", "text": text }]);
        self.request(
            "session/prompt",
            json!({ "sessionId": session, "prompt": prompt }),
        )
    }

    pub fn cancel(&self, session: &str) {
        self.notify("session/cancel", json!({ "sessionId": session }));
    }

    /// `None` tells the agent the turn was cancelled before anyone answered.
    pub fn answer(&self, request: Value, choice: Option<&str>) {
        let outcome = match choice {
            Some(id) => json!({ "outcome": "selected", "optionId": id }),
            None => json!({ "outcome": "cancelled" }),
        };
        self.put(json!({ "id": request, "result": { "outcome": outcome } }));
    }
}

/// The settings in an answer to `session/set_config_option`, which may have changed others too.
pub fn settings_in(told: &Value) -> Option<Vec<Setting>> {
    let part = told.get("configOptions")?.clone();
    let settings = serde_json::from_value::<Vec<acp::SessionConfigOption>>(part);
    settings.map(update::settings).ok()
}

fn session(id: String, told: Value) -> Session {
    let part = |name: &str| told.get(name).cloned().unwrap_or(Value::Null);
    let modes = serde_json::from_value::<acp::SessionModeState>(part("modes")).ok();
    let settings = settings_in(&told).unwrap_or_default();
    // Agents send their modes a second time as a setting, which then is the one to use.
    let is_offered = settings
        .iter()
        .any(|one| one.category.as_deref() == Some("mode"));
    Session {
        id,
        modes: modes.filter(|_| !is_offered).map(update::modes),
        settings,
    }
}

async fn read(
    output: impl AsyncRead + Unpin,
    incoming: mpsc::Sender<Incoming>,
    replaying: Arc<AtomicBool>,
    lines: mpsc::WeakUnboundedSender<String>,
) {
    let mut reader = Lines::new(output);
    let refuse = |request: &Value| {
        let error = json!({ "code": -32601, "message": "not offered by this client" });
        if let Some(lines) = lines.upgrade() {
            let reply = json!({ "jsonrpc": "2.0", "id": request, "error": error });
            let _ = lines.send(format!("{reply}\n"));
        }
    };
    loop {
        let message = match reader.next(|| !replaying.load(Ordering::Relaxed)).await {
            Ok(Line::Message(message)) => message,
            Ok(Line::Bad(start)) => {
                let said = Incoming::Ignored(format!("not a message: {start}"));
                if incoming.send(said).await.is_err() {
                    return;
                }
                continue;
            }
            Err(why) => {
                let _ = incoming.send(Incoming::Closed(why)).await;
                return;
            }
        };
        let Some(heard) = understand(message, &refuse) else {
            continue;
        };
        if incoming.send(heard).await.is_err() {
            return;
        }
    }
}

fn understand(mut message: Value, refuse: &impl Fn(&Value)) -> Option<Incoming> {
    let request = message.get("id").cloned().filter(|id| !id.is_null());
    let Some(method) = message["method"].as_str().map(str::to_owned) else {
        let id = request?.as_u64()?;
        // Some agents write both, the one that does not apply as `null`.
        let error = message.get("error").filter(|error| !error.is_null());
        let result = match error {
            Some(error) => Err(RpcError {
                code: error["code"].as_i64().unwrap_or_default(),
                message: error["message"].as_str().unwrap_or_default().to_owned(),
            }),
            None => Ok(message["result"].take()),
        };
        return Some(Incoming::Answered { id, result });
    };
    let params = message["params"].take();
    match (&*method, request) {
        ("session/update", None) => match update::update(params) {
            Ok((session, update)) => Some(Incoming::Update {
                session,
                update: update?,
            }),
            Err(why) => Some(Incoming::Ignored(why)),
        },
        ("session/request_permission", Some(request)) => match update::permission(params) {
            Ok((session, permission)) => Some(Incoming::Permission {
                request,
                session,
                permission: Box::new(permission),
            }),
            Err(why) => {
                refuse(&request);
                Some(Incoming::Ignored(why))
            }
        },
        (_, Some(request)) => {
            refuse(&request);
            Some(Incoming::Ignored(format!(
                "asked for `{method}`, which is not offered"
            )))
        }
        _ => Some(Incoming::Ignored(format!(
            "unknown notification `{method}`"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncBufReadExt, BufReader, DuplexStream, Lines as Text, ReadHalf, WriteHalf};

    use super::*;

    struct Fake {
        read: Text<BufReader<ReadHalf<DuplexStream>>>,
        write: WriteHalf<DuplexStream>,
    }

    impl Fake {
        async fn heard(&mut self) -> Value {
            let line = self.read.next_line().await.unwrap().unwrap();
            serde_json::from_str(&line).unwrap()
        }

        async fn say(&mut self, message: Value) {
            let line = format!("{message}\n");
            self.write.write_all(line.as_bytes()).await.unwrap();
        }
    }

    fn pair() -> (Client, mpsc::Receiver<Incoming>, Fake) {
        let (ours, theirs) = tokio::io::duplex(64 * 1024);
        let (read, write) = tokio::io::split(ours);
        let (client, incoming) = Client::over(read, write);
        let (read, write) = tokio::io::split(theirs);
        let read = BufReader::new(read).lines();
        (client, incoming, Fake { read, write })
    }

    const SOON: Duration = Duration::from_secs(5);

    #[test]
    fn a_mode_offered_as_a_setting_is_not_offered_twice() {
        let modes = json!({
            "currentModeId": "agent",
            "availableModes": [{ "id": "agent", "name": "Auto review" }],
        });
        let setting = |category: &str| {
            json!({ "id": category, "name": category, "category": category, "type": "select",
                "currentValue": "agent", "options": [{ "value": "agent", "name": "Auto review" }] })
        };
        let told = json!({ "modes": modes, "configOptions": [setting("mode")] });
        assert!(session("s".into(), told).modes.is_none());
        let told = json!({ "modes": modes, "configOptions": [setting("model")] });
        assert!(session("s".into(), told).modes.is_some());
    }

    #[test]
    fn an_answer_with_an_empty_error_beside_it_is_an_answer() {
        let told = json!({ "id": 3, "result": { "stopReason": "end_turn" }, "error": null });
        let heard = understand(told, &|_: &Value| ());
        assert!(
            matches!(
                heard,
                Some(Incoming::Answered {
                    id: 3,
                    result: Ok(_)
                })
            ),
            "{heard:?}"
        );
    }

    #[tokio::test]
    async fn another_protocol_version_is_refused() {
        let (client, mut incoming, mut agent) = pair();
        let talk = tokio::spawn(async move {
            let asked = agent.heard().await;
            assert_eq!(asked["params"]["clientCapabilities"], json!({}));
            agent
                .say(json!({ "id": asked["id"], "result": { "protocolVersion": 2 } }))
                .await;
        });
        let refused = client.initialize(&mut incoming, "1", SOON).await;
        assert!(matches!(refused, Err(CallError::Version(2))), "{refused:?}");
        talk.await.unwrap();
    }

    #[tokio::test]
    async fn updates_arrive_before_the_answer_that_follows_them_and_the_unknown_is_skipped() {
        let (client, mut incoming, mut agent) = pair();
        let id = client.prompt("s", "hi");
        assert_eq!(agent.heard().await["method"], "session/prompt");
        let update = |update: Value| json!({ "method": "session/update", "params": { "sessionId": "s", "update": update } });
        agent
            .say(update(json!({ "sessionUpdate": "brand_new" })))
            .await;
        let text = json!({
            "sessionUpdate": "agent_message_chunk",
            "content": { "type": "text", "text": "hello" },
        });
        agent.say(update(text)).await;
        agent
            .say(json!({ "id": "q", "method": "fs/read_text_file", "params": {} }))
            .await;
        agent
            .say(json!({ "id": id, "result": { "stopReason": "end_turn" } }))
            .await;
        assert!(matches!(incoming.recv().await, Some(Incoming::Ignored(_))));
        assert!(matches!(
            incoming.recv().await,
            Some(Incoming::Update { update: Update::Text(text), .. }) if text == "hello"
        ));
        assert!(matches!(incoming.recv().await, Some(Incoming::Ignored(_))));
        assert!(matches!(
            incoming.recv().await,
            Some(Incoming::Answered { .. })
        ));
        assert_eq!(agent.heard().await["error"]["code"], -32601);
    }

    #[tokio::test]
    async fn a_permission_question_is_answered_under_its_own_number() {
        let (client, mut incoming, mut agent) = pair();
        agent
            .say(
                json!({ "id": 7, "method": "session/request_permission", "params": {
                "sessionId": "s",
                "toolCall": { "toolCallId": "t", "title": "rm -rf build" },
                "options": [{ "optionId": "yes", "name": "Allow", "kind": "allow_once" }],
            } }),
            )
            .await;
        let Some(Incoming::Permission {
            request,
            permission,
            ..
        }) = incoming.recv().await
        else {
            panic!()
        };
        assert_eq!(permission.tool.title.as_deref(), Some("rm -rf build"));
        client.answer(request, Some(&permission.choices[0].id));
        let answered = agent.heard().await;
        assert_eq!(answered["id"], 7);
        assert_eq!(answered["result"]["outcome"]["optionId"], "yes");
    }

    #[tokio::test]
    async fn an_agent_that_leaves_ends_the_wait() {
        let (client, mut incoming, agent) = pair();
        drop(agent);
        let ended = client
            .call(&mut incoming, "session/new", json!({}), SOON, drop)
            .await;
        assert!(matches!(ended, Err(CallError::Closed(Closed::Exited))));
    }
}

//! Carries out one tool call: who is calling, on which workspace, for how long the caller waits.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use apivo_agent::{
    fence::fence,
    guide,
    policy::{Access, Ceiling},
    tools::{self, WAIT_SECONDS},
    wire::{Call, Outcome},
};
use serde_json::{Map, Value, json};
use tokio::{
    sync::{mpsc::UnboundedSender, watch},
    task::AbortHandle,
};

use super::{
    AgentClient, Allowance, Seat, connect, edit, look,
    outward::Outward,
    pages::{HAS_OFFSET, page, part},
    panel::AgentWorking,
    replace, results, send, settings_tool, spec_tool, tests_tool,
    undo::{self, UNDO},
    variables,
};
use crate::{ApiError, App, AppEvent, ctx::Ctx, domain::chat, space::lock};

/// Quiet for longer than this and the next change starts a new turn.
const IDLE: i64 = 5 * 60 * 1000;
/// How long an answer waits for `read_result`.
const FORGET: Duration = Duration::from_secs(60 * 60);
const OFF: &str = "AI agents are turned off in this app's settings.";
pub(super) const STOPPED: &str = "The user stopped this.";

pub(crate) struct Job {
    pub session: String,
    pub workspace: String,
    pub by: String,
    pub tool: String,
    /// The item the call works on, when it names one.
    pub item: Option<(String, String)>,
    done: watch::Receiver<Option<Outcome>>,
    pub abort: AbortHandle,
    waiting: Arc<AtomicBool>,
    at: Instant,
}

impl Job {
    /// Neither answered nor stopped.
    fn is_running(&self) -> bool {
        self.done.has_changed().is_ok() && self.done.borrow().is_none()
    }
}

/// Tells the windows when a call ends, also when it is stopped halfway.
struct Running {
    sender: Option<watch::Sender<Option<Outcome>>>,
    app: App,
    workspace: String,
}

impl Running {
    fn end(&mut self) {
        // Before the event, so whoever asks then no longer sees this call.
        if self.sender.take().is_some() {
            let workspace = Some(self.workspace.clone());
            self.app.emit(workspace, AppEvent::AgentChanged);
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.end();
    }
}

/// What a tool gives back before it goes through the covering door.
pub(super) enum Reply {
    Data(Value),
    /// Data of the app, then content a server sent, in its own marked block.
    Fenced(Value, String),
    Text(String),
}

/// Methods of the app the tools may call. Anything not listed here cannot be reached by an agent.
const ALLOWED: [&str; 21] = [
    "item.move",
    "item.read",
    "item.lineage",
    "item.remove",
    "history.list",
    "history.open",
    "problem.list",
    "request.send",
    "run.item",
    "run.list",
    "run.open",
    "run.rows",
    "run.stop",
    "settings.change",
    "settings.get",
    "sync.questions",
    "trash.restore",
    "variables.keep",
    "variables.local",
    "variables.visible",
    "workspace.info",
];

pub(super) async fn route(ctx: &Ctx, method: &str, params: Value) -> Result<Value, String> {
    if !ALLOWED.contains(&method) {
        return Err(format!("agents may not use {method}"));
    }
    let done = ctx.app.route(ctx.clone(), method, params).await;
    done.map_err(|error| error.message)
}

impl App {
    /// Runs one tool for an agent. Dropping the future cancels it, closing any open question.
    pub async fn call_tool(
        &self,
        call: Call,
        client: Option<Arc<dyn AgentClient>>,
        progress: Option<UnboundedSender<String>>,
    ) -> Outcome {
        match self.start_tool(call, client, progress).await {
            Ok(outcome) => outcome,
            Err(reason) => Outcome::failed(reason),
        }
    }

    async fn start_tool(
        &self,
        mut call: Call,
        client: Option<Arc<dyn AgentClient>>,
        progress: Option<UnboundedSender<String>>,
    ) -> Result<Outcome, String> {
        if !self.settings().agents.enabled {
            return Err(OFF.into());
        }
        if !tools::all().iter().any(|tool| tool.name == call.tool) {
            return Err(format!("there is no tool named {}", call.tool));
        }
        // What its turn is journalled under, when the call comes from the chat panel.
        let mut journal = None;
        let mut allowance = None;
        if let Some(chat) = self.chats().caller(&call.session) {
            if chat.stopped {
                return Err(STOPPED.into());
            }
            allowance = chat.allowance;
            if let Some(allowance) = &allowance {
                allowance.lets_tool(&call.tool)?;
            }
            call.session = chat.label;
            call.by.name = chat.name.into();
            journal = Some(chat.journal);
        } else if chat::is_reserved(&call.session) {
            // The code of a conversation that is over, or an outside agent posing as one.
            call.session = "ended".into();
        }
        let ctx = self.agent_ctx(call.workspace.as_deref()).await?;
        let workspace = ctx.space().map_err(said)?.id.clone();
        if call.tool == "read_result"
            && let Some(id) = call.args.get("id").and_then(Value::as_str)
            && id.starts_with("job:")
        {
            return self.wait_for(id, &workspace, &call.session).await;
        }
        let number = self.agents().last.fetch_add(1, Ordering::Relaxed) + 1;
        let id = format!("job:{number}");
        let waiting = Arc::new(AtomicBool::new(false));
        let (sender, done) = watch::channel(None);
        let session = call.session.clone();
        let session_of_job = session.clone();
        let by = call.by.name.clone();
        let tool = call.tool.clone();
        let item = named_item(&ctx, &call.args).await;
        let asked = waiting.clone();
        let app = self.clone();
        let on = workspace.clone();
        let mut running = Running {
            sender: Some(sender),
            app,
            workspace: on,
        };
        if let Some(journal) = journal {
            call.session = journal;
        }
        let task = tokio::spawn(async move {
            let outcome = perform(ctx, call, client, progress, asked, allowance).await;
            if let Some(sender) = &running.sender {
                let _ = sender.send(Some(outcome));
            }
            running.end();
        });
        let job = Job {
            session,
            workspace: workspace.clone(),
            by,
            tool,
            item,
            done,
            abort: task.abort_handle(),
            waiting,
            at: Instant::now(),
        };
        {
            let mut jobs = lock(&self.agents().jobs);
            // Answers nobody came back for.
            jobs.retain(|_, job| job.is_running() || job.at.elapsed() < FORGET);
            jobs.insert(id.clone(), job);
        }
        self.emit(Some(workspace.clone()), AppEvent::AgentChanged);
        self.wait_for(&id, &workspace, &session_of_job).await
    }

    /// Waits a while for a job. A caller that goes away before hearing anything cancels it.
    async fn wait_for(&self, id: &str, workspace: &str, session: &str) -> Result<Outcome, String> {
        let gone = || format!("there is no call {id} waiting; its answer was already given");
        let (mut done, waiting) = {
            let jobs = lock(&self.agents().jobs);
            // Another agent's call is not this one's to read.
            let job = jobs
                .get(id)
                .filter(|job| job.workspace == workspace && job.session == session);
            let job = job.ok_or_else(gone)?;
            (job.done.clone(), job.waiting.clone())
        };
        let wait = self.agents().wait.get().copied();
        let wait = wait.unwrap_or(Duration::from_secs(WAIT_SECONDS));
        let mut guard = Cancel {
            app: self,
            id,
            armed: true,
        };
        let waited = tokio::time::timeout(wait, done.wait_for(Option::is_some)).await;
        guard.armed = false;
        match waited {
            Ok(Ok(outcome)) => {
                let outcome = outcome.clone();
                lock(&self.agents().jobs).remove(id);
                outcome.ok_or_else(gone)
            }
            // The task ended without an answer: it was stopped.
            Ok(Err(_)) => {
                lock(&self.agents().jobs).remove(id);
                Err(STOPPED.into())
            }
            Err(_) => {
                let status = match waiting.load(Ordering::Relaxed) {
                    true => "waiting_for_user",
                    false => "running",
                };
                let next = "Call read_result with this id to wait for the answer. It runs once.";
                let told = json!({ "status": status, "id": id, "next": next });
                Ok(Outcome::done(told.to_string()))
            }
        }
    }

    /// Calls running now in a workspace.
    pub(super) fn working_agents(&self, workspace: &str) -> Vec<AgentWorking> {
        let jobs = lock(&self.agents().jobs);
        let mut running: Vec<&Job> = jobs
            .values()
            .filter(|job| job.workspace == workspace && job.is_running())
            .collect();
        // Oldest first: the order of a map changes between two reads, and the status line with it.
        running.sort_by_key(|job| job.at);
        running
            .into_iter()
            .map(|job| AgentWorking {
                session: job.session.clone(),
                by: job.by.clone(),
                tool: job.tool.clone(),
                about: job
                    .item
                    .as_ref()
                    .map(|one| one.1.clone())
                    .unwrap_or_default(),
                item: job.item.as_ref().map(|one| one.0.clone()),
                waiting: job.waiting.load(Ordering::Relaxed),
            })
            .collect()
    }

    /// Stops the calls of one session, or of every session in a workspace.
    pub(crate) fn stop_agents(&self, workspace: Option<&str>, session: Option<&str>) {
        // The socket knows a conversation of the chat panel by its code.
        let chat = session.and_then(|code| self.chats().caller(code));
        let session = chat.as_ref().map(|chat| &*chat.label).or(session);
        for job in lock(&self.agents().jobs).values() {
            let here = workspace.is_none_or(|id| job.workspace == id);
            if here && session.is_none_or(|one| job.session == one) {
                job.abort.abort();
            }
        }
    }

    /// The workspace an agent names, or the only one open in the app.
    async fn agent_ctx(&self, path: Option<&str>) -> Result<Ctx, String> {
        let here = |space| Ctx {
            app: self.clone(),
            space,
            monitor: None,
            agent: None,
        };
        let id = match path {
            Some(path) => {
                let path = PathBuf::from(path);
                match self.space_at(&path) {
                    Some(space) => space.id.clone(),
                    None => self.attach(&path).await.map_err(said)?,
                }
            }
            None => self.only_open_workspace().ok_or_else(|| {
                let known = self.db().workspaces().unwrap_or_default();
                let list: Vec<String> = known
                    .iter()
                    .map(|one| format!("- {} ({})", one.name, one.path))
                    .collect();
                format!(
                    "No workspace was named. Start the server inside a workspace folder, or with: apivo mcp --workspace <folder>. Known workspaces:\n{}",
                    list.join("\n")
                )
            })?,
        };
        let ctx = here(self.space(&id));
        ctx.files(|files| {
            files.reload()?;
            files.reload_manifest()
        })
        .await
        .map_err(said)?;
        Ok(ctx)
    }
}

struct Cancel<'a> {
    app: &'a App,
    id: &'a str,
    armed: bool,
}

impl Drop for Cancel<'_> {
    fn drop(&mut self) {
        if self.armed
            && let Some(job) = lock(&self.app.agents().jobs).remove(self.id)
        {
            job.abort.abort();
        }
    }
}

/// The first item the arguments point at, with its name, for the status line.
async fn named_item(ctx: &Ctx, args: &Map<String, Value>) -> Option<(String, String)> {
    let first = |key: &str| args.get(key)?.as_array()?.first().cloned();
    let id = args
        .get("id")
        .or_else(|| args.get("collection"))
        .cloned()
        .or_else(|| first("ids"))
        .or_else(|| first("items"))
        .or_else(|| first("changes")?.get("id").cloned())?;
    let id = id.as_str()?.to_owned();
    let wanted = id.clone();
    let name = ctx
        .files(move |files| Ok(files.get(&wanted)?.doc.name().to_owned()))
        .await
        .ok()?;
    Some((id, name))
}

fn said(error: ApiError) -> String {
    error.message
}

async fn perform(
    mut ctx: Ctx,
    call: Call,
    client: Option<Arc<dyn AgentClient>>,
    progress: Option<UnboundedSender<String>>,
    waiting: Arc<AtomicBool>,
    allowance: Option<Arc<Allowance>>,
) -> Outcome {
    let tool = call.tool.clone();
    let outward = Outward::new(&ctx).await;
    let outward = match outward {
        Ok(outward) => outward,
        // Without knowing the secrets nothing may be shown.
        Err(error) => return Outcome::failed(error.message),
    };
    let offset = call.args.get("offset").and_then(Value::as_u64);
    let done = seated(&mut ctx, &call, client, progress, waiting, allowance).await;
    let done = match done {
        Ok(()) => dispatch(&ctx, &tool, call.args).await,
        Err(reason) => Err(reason),
    };
    // A send may have brought new secrets, so look again before showing anything.
    let outward = Outward::new(&ctx).await.unwrap_or(outward);
    match done {
        Ok(Reply::Data(value)) => {
            let text = outward.value(value).to_string();
            Outcome::done(match HAS_OFFSET.contains(&&*tool) {
                true => part(text, offset),
                false => page(text),
            })
        }
        Ok(Reply::Fenced(value, server)) => {
            let code = apivo_store::new_id();
            let server = page(outward.text(&server));
            let text = format!("{}\n{}", outward.value(value), fence(&code, &server));
            Outcome::done(text)
        }
        Ok(Reply::Text(text)) => Outcome::done(page(outward.text(&text))),
        Err(reason) => Outcome::failed(page(outward.text(&reason))),
    }
}

async fn seated(
    ctx: &mut Ctx,
    call: &Call,
    client: Option<Arc<dyn AgentClient>>,
    progress: Option<UnboundedSender<String>>,
    waiting: Arc<AtomicBool>,
    allowance: Option<Arc<Allowance>>,
) -> Result<(), String> {
    let ceiling = ctx
        .files(|files| Ok(Ceiling::read(files.manifest().extra.get("agents"))))
        .await
        .map_err(said)?;
    let mut by = call.by.clone();
    by.name = by.name.trim().chars().take(80).collect();
    // The panel would take the second one for the user's own undo.
    if by.name.is_empty() || by.name.eq_ignore_ascii_case(UNDO) {
        by.name = "unnamed agent".into();
    }
    let workspace = ctx.space().map_err(said)?.id.clone();
    let turn = ctx
        .db()
        .agent_turn_for(&workspace, &call.session, &by.name, &by.program, IDLE)
        .map_err(|error| error.to_string())?;
    let mut seat = Seat {
        by,
        session: call.session.clone(),
        turn,
        access: Access::Read,
        ceiling,
        client,
        waiting,
        allowance,
        progress,
        approved: Arc::default(),
    };
    let connected = !matches!(call.tool.as_str(), "workspace" | "guide");
    ctx.agent = Some(Arc::new(Seat {
        progress: None,
        ..seat.renamed(&seat.by.name, turn)
    }));
    let access = match connected {
        true => connect::access(ctx).await?,
        false => {
            let known = ctx.db().agent_connection(&workspace, &seat.by.name);
            let known = known.map_err(|error| error.to_string())?;
            known
                .and_then(|one| Access::read(&one.access))
                .unwrap_or_default()
        }
    };
    seat.access = seat.ceiling.cap(access);
    ctx.agent = Some(Arc::new(seat));
    Ok(())
}

/// Reads the arguments of a tool, saying which one is wrong.
pub(super) fn args<T: serde::de::DeserializeOwned>(args: Map<String, Value>) -> Result<T, String> {
    serde_json::from_value(Value::Object(args)).map_err(|error| format!("bad arguments: {error}"))
}

async fn dispatch(ctx: &Ctx, tool: &str, given: Map<String, Value>) -> Result<Reply, String> {
    match tool {
        "guide" => Ok(match given.get("topic").and_then(Value::as_str) {
            Some(topic) => Reply::Text(
                guide::read(topic)
                    .ok_or_else(|| format!("there is no topic {topic}"))?
                    .into(),
            ),
            None => Reply::Data(json!({ "topics": guide::TOPICS })),
        }),
        "workspace" => look::workspace(ctx).await,
        "find" => look::find(ctx, args(given)?).await,
        "read" => look::read(ctx, args(given)?).await,
        "variables" => look::variables(ctx, given).await,
        "list_results" => results::list_results(ctx, args(given)?).await,
        "read_result" => results::read_result(ctx, args(given)?).await,
        "create" => edit::create(ctx, args(given)?).await,
        "edit" => edit::edit(ctx, args(given)?).await,
        "move" => edit::relocate(ctx, args(given)?).await,
        "delete" => edit::delete(ctx, args(given)?).await,
        "replace_text" => replace::replace_text(ctx, args(given)?).await,
        "compare_spec" => spec_tool::compare_spec(ctx, args(given)?).await,
        "apply_spec" => spec_tool::apply_spec(ctx, args(given)?).await,
        "set_variables" => variables::set_variables(ctx, args(given)?).await,
        "send_request" => send::send_request(ctx, args(given)?).await,
        "run_tests" => tests_tool::run_tests(ctx, args(given)?).await,
        "settings" => settings_tool::settings(ctx, args(given)?).await,
        "undo" => undo::tool(ctx, args(given)?).await,
        _ => Err(format!("there is no tool named {tool}")),
    }
}

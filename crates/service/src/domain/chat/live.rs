//! One agent process and the conversation it is having: what it says goes into the transcript, what
//! it asks goes to the user, and a turn always ends, also when the process does not.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use apivo_acp::{
    Choice, ChoiceKind, Client, Closed, Command, Incoming, Modes, PlanEntry, Setting, ToolLine,
    Update, Usage, settings_in,
};
use apivo_agent::tools;
use apivo_local::now;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::{
    sync::{Notify, mpsc},
    time::Instant,
};
use ts_rs::TS;

use super::{
    agents::Known,
    entries::{ChatEntry, ChatItem, ChatNotice, ChatStop, Transcript},
    prompt,
};
use crate::{
    App, AppEvent,
    app::WeakApp,
    ctx::Ctx,
    domain::agent::{Covering, covering},
};

/// Changes are written and announced at most this often, not once per word.
const PACE: Duration = Duration::from_millis(50);
/// A process nobody talked to for this long is ended; the next message starts it again.
const IDLE: Duration = Duration::from_secs(15 * 60);
/// Names a tool of this app can reach an agent's question under. A bare name is not enough, since
/// agents have their own tools called `read` or `edit`.
const OURS: [&str; 6] = [
    "mcp__apivo__",
    "mcp_apivo_",
    "apivo__",
    "apivo_",
    "apivo.",
    "apivo/",
];

/// A question of the agent about its own tools, open in the conversation.
#[derive(Clone, Debug, Serialize, TS)]
pub(crate) struct ChatQuestion {
    pub id: u32,
    pub tool: ToolLine,
    pub choices: Vec<Choice>,
}

/// A message typed while the agent was still working.
#[derive(Clone, Debug, Serialize, TS)]
pub(crate) struct ChatQueued {
    pub id: u32,
    pub text: String,
}

struct Open {
    /// The number to answer the agent under.
    request: Value,
    entry: usize,
    question: ChatQuestion,
}

struct Running {
    /// 0 until the prompt has left.
    request: u64,
    /// Where this turn starts in the transcript.
    from: usize,
}

pub(super) struct State {
    pub transcript: Transcript,
    running: Option<Running>,
    pub stopping_since: Option<i64>,
    /// Set from Stop until the next message: the agent's calls into the app are refused.
    stopped: bool,
    queue: VecDeque<(ChatQueued, Vec<ChatItem>)>,
    open: Vec<Open>,
    /// Where each tool call is in the transcript.
    tools: HashMap<String, usize>,
    pub modes: Option<Modes>,
    pub settings: Vec<Setting>,
    pub commands: Vec<Command>,
    pub usage: Option<Usage>,
    /// Which turn this is, so each has its own line of Agent activity.
    turns: u32,
    numbered: u32,
    used: Instant,
    /// The app is ending the process, so its end is nothing to report.
    closing: bool,
    forced: bool,
    changed: bool,
    door: Arc<Covering>,
}

pub(super) struct Live {
    pub chat: String,
    pub workspace: String,
    pub agent: &'static Known,
    /// Tells this conversation's calls into the app apart. Never written anywhere.
    pub code: String,
    pub session: String,
    pub resumable: bool,
    pub client: Client,
    state: Mutex<State>,
    wake: Notify,
    app: WeakApp,
}

/// What a turn is called in the journal of agents.
pub(super) fn journal(chat: &str, turn: u32) -> String {
    format!("chat:{chat}:{turn}")
}

/// What the jobs of one conversation are filed under.
pub(super) fn label(chat: &str) -> String {
    format!("chat:{chat}")
}

/// Whether the agent asks about a tool of this app, which the app's own permissions still guard.
fn is_ours(tool: &ToolLine) -> bool {
    let Some(name) = &tool.name else { return false };
    let called = OURS.iter().find_map(|prefix| name.strip_prefix(prefix));
    let known = called.is_some_and(|called| tools::all().iter().any(|one| one.name == called));
    let runs = tool.kind.as_deref() == Some("execute");
    let touches = tool.locations.as_ref().is_some_and(|all| !all.is_empty());
    known && !runs && !touches
}

/// What the live process can tell, beyond what is on disk.
pub(super) struct Seen {
    pub running: bool,
    pub stopping_since: Option<i64>,
    pub queue: Vec<ChatQueued>,
    pub questions: Vec<ChatQuestion>,
    pub modes: Option<Modes>,
    pub settings: Vec<Setting>,
    pub commands: Vec<Command>,
    pub usage: Option<Usage>,
}

/// What a new process starts from.
pub(super) struct Start {
    pub transcript: Transcript,
    pub modes: Option<Modes>,
    pub settings: Vec<Setting>,
    pub commands: Vec<Command>,
    /// Turns this conversation has had.
    pub turns: u32,
    pub door: Covering,
}

impl Live {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        app: &App,
        chat: String,
        workspace: String,
        agent: &'static Known,
        code: String,
        session: String,
        resumable: bool,
        client: Client,
        start: Start,
    ) -> Arc<Self> {
        Arc::new(Self {
            chat,
            workspace,
            agent,
            code,
            session,
            resumable,
            client,
            state: Mutex::new(State {
                transcript: start.transcript,
                running: None,
                stopping_since: None,
                stopped: false,
                queue: VecDeque::new(),
                open: vec![],
                tools: HashMap::new(),
                modes: start.modes,
                settings: start.settings,
                commands: start.commands,
                usage: None,
                turns: start.turns,
                numbered: 0,
                used: Instant::now(),
                closing: false,
                forced: false,
                changed: true,
                door: Arc::new(start.door),
            }),
            wake: Notify::new(),
            app: app.downgrade(),
        })
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_running(&self) -> bool {
        self.state().running.is_some()
    }

    /// What the turn under way is journalled under, and whether the user stopped it.
    pub fn turn(&self) -> (String, bool) {
        let state = self.state();
        (journal(&self.chat, state.turns), state.stopped)
    }

    /// How long nothing has been asked of it, when it is idle.
    pub fn idle_since(&self) -> Option<Instant> {
        let state = self.state();
        (state.running.is_none() && state.queue.is_empty()).then_some(state.used)
    }

    pub fn seen(&self) -> Seen {
        let state = self.state();
        Seen {
            running: state.running.is_some(),
            stopping_since: state.stopping_since,
            queue: state.queue.iter().map(|(one, _)| one.clone()).collect(),
            questions: state
                .open
                .iter()
                .map(|open| open.question.clone())
                .collect(),
            modes: state.modes.clone(),
            settings: state.settings.clone(),
            commands: state.commands.clone(),
            usage: state.usage.clone(),
        }
    }

    fn ctx(&self) -> Option<Ctx> {
        let app = self.app.upgrade()?;
        let space = app.space(&self.workspace)?;
        Some(Ctx {
            app,
            space: Some(space),
            monitor: None,
            agent: None,
        })
    }

    /// Writes what changed and tells the windows.
    pub fn publish(&self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let mut state = self.state();
        let door = state.door.clone();
        let wrote = state.transcript.flush(&app, &door);
        let changed = std::mem::take(&mut state.changed);
        drop(state);
        if wrote || changed {
            let chat = self.chat.clone();
            app.emit(Some(self.workspace.clone()), AppEvent::ChatChanged { chat });
        }
    }

    fn touch(&self, state: &mut State) {
        state.changed = true;
        self.wake.notify_one();
    }

    /// Takes a message: sends it now, or after the turns ahead of it.
    pub async fn send(&self, text: String, items: Vec<ChatItem>) {
        {
            let mut state = self.state();
            state.used = Instant::now();
            if state.running.is_some() {
                state.numbered += 1;
                let id = state.numbered;
                state.queue.push_back((ChatQueued { id, text }, items));
                self.touch(&mut state);
                drop(state);
                return self.publish();
            }
            self.open_turn(&mut state, &text, &items);
        }
        self.publish();
        self.prompt(text, items).await;
    }

    fn open_turn(&self, state: &mut State, text: &str, items: &[ChatItem]) {
        let from = state.transcript.push(ChatEntry::User {
            text: text.to_owned(),
            items: items.to_vec(),
            plan: vec![],
        });
        self.mark_running(state, from);
    }

    fn mark_running(&self, state: &mut State, from: usize) {
        state.running = Some(Running { request: 0, from });
        state.stopped = false;
        state.stopping_since = None;
        state.used = Instant::now();
        state.turns += 1;
        state.tools.clear();
        self.touch(state);
    }

    /// Sends the message already recorded at `from`, while the process was starting.
    pub async fn begin(&self, from: usize, text: String, items: Vec<ChatItem>) {
        self.mark_running(&mut self.state(), from);
        self.publish();
        self.prompt(text, items).await;
    }

    pub fn set_mode(&self, mode: &str) {
        let params = json!({ "sessionId": self.session, "modeId": mode });
        self.client.request("session/set_mode", params);
        let mut state = self.state();
        if let Some(modes) = &mut state.modes {
            mode.clone_into(&mut modes.current);
        }
        self.touch(&mut state);
        drop(state);
        self.publish();
    }

    pub fn set_setting(&self, id: &str, value: &str) {
        let params = json!({ "sessionId": self.session, "configId": id, "value": value });
        self.client.request("session/set_config_option", params);
        let mut state = self.state();
        if let Some(setting) = state.settings.iter_mut().find(|one| one.id == id) {
            value.clone_into(&mut setting.current);
        }
        self.touch(&mut state);
        drop(state);
        self.publish();
    }

    /// Sends the message of the turn just opened.
    async fn prompt(&self, text: String, items: Vec<ChatItem>) {
        let written = match self.ctx() {
            Some(ctx) => {
                let door = covering(&ctx).await;
                if let Ok(door) = door {
                    self.state().door = Arc::new(door);
                }
                prompt::written(&ctx, &text, &items).await
            }
            None => Err(crate::ApiError::refused("the workspace was closed")),
        };
        let mut state = self.state();
        if state.stopped {
            self.end_turn(&mut state, ChatStop::Stopped);
        } else {
            match written {
                Ok(written) => {
                    let id = self.client.prompt(&self.session, &written);
                    if let Some(running) = &mut state.running {
                        running.request = id;
                    }
                }
                Err(error) => {
                    state.transcript.push(ChatEntry::Notice {
                        notice: ChatNotice::Refused,
                        detail: vec![error.message],
                    });
                    self.end_turn(&mut state, ChatStop::Failed);
                }
            }
        }
        drop(state);
        self.publish();
    }

    /// Closes what is open and records what the turn changed.
    fn end_turn(&self, state: &mut State, stop: ChatStop) {
        let Some(running) = state.running.take() else {
            return;
        };
        state.stopping_since = None;
        state.used = Instant::now();
        self.cancel_questions(state);
        let turn = self.changes(state.turns);
        state.transcript.push(ChatEntry::End {
            stop,
            turn: turn.map(|(turn, _)| turn),
            changed: turn.map_or(0, |(_, changed)| changed),
        });
        // Secrets learned during the turn also cover what was written early in it.
        state.transcript.touch_from(running.from);
        self.touch(state);
    }

    /// The journal line of a turn and how many things it changed.
    fn changes(&self, turn: u32) -> Option<(i64, u32)> {
        let app = self.app.upgrade()?;
        let session = journal(&self.chat, turn);
        let turns = app.db().agent_turns(&self.workspace, u32::MAX).ok()?;
        let found = turns.into_iter().find(|one| one.session == session)?;
        let steps = app
            .db()
            .agent_steps_listed(app.key().ok()?, found.id)
            .ok()?;
        let changed = steps.iter().filter(|step| step.kind != "send").count();
        Some((found.id, u32::try_from(changed).unwrap_or(u32::MAX)))
    }

    fn cancel_questions(&self, state: &mut State) {
        for open in std::mem::take(&mut state.open) {
            self.client.answer(open.request, None);
            state.transcript.change(open.entry, |entry| {
                if let ChatEntry::Asked { open, .. } = entry {
                    *open = false;
                }
            });
        }
    }

    /// Stops the turn: the app's own work for it ends at once, and the agent is told to. Returns the
    /// messages that were waiting, for the user to keep or send again.
    pub fn stop(&self) -> Vec<String> {
        let mut state = self.state();
        let waiting = state.queue.drain(..).map(|(one, _)| one.text).collect();
        if state.running.is_some() {
            state.stopped = true;
            state.stopping_since = Some(now());
            self.cancel_questions(&mut state);
            self.client.cancel(&self.session);
            if let Some(app) = self.app.upgrade() {
                app.stop_agents(Some(&self.workspace), Some(&label(&self.chat)));
            }
        }
        self.touch(&mut state);
        drop(state);
        self.publish();
        waiting
    }

    /// Ends the process of an agent that would not stop.
    pub fn force(self: &Arc<Self>) {
        self.stop();
        self.state().forced = true;
        let live = self.clone();
        std::thread::spawn(move || {
            if let Some(process) = live.client.process() {
                process.kill();
            }
        });
    }

    /// Asks the process to leave, and ends it if it does not. Returns at once.
    pub fn shut(self: &Arc<Self>) {
        self.close();
        let live = self.clone();
        std::thread::spawn(move || live.wait_gone());
    }

    /// The first half of ending: nothing more is asked, and its input closes.
    pub fn close(&self) {
        let mut state = self.state();
        state.closing = true;
        if state.running.is_some() {
            state.stopped = true;
            self.cancel_questions(&mut state);
            self.end_turn(&mut state, ChatStop::Stopped);
        }
        drop(state);
        self.publish();
        self.client.close();
    }

    /// Blocks until the process and what it started are gone.
    pub fn wait_gone(&self) {
        if let Some(process) = self.client.process() {
            process.stop();
        }
    }

    pub fn unqueue(&self, id: u32) {
        let mut state = self.state();
        state.queue.retain(|(one, _)| one.id != id);
        self.touch(&mut state);
        drop(state);
        self.publish();
    }

    /// `None` for `choice` cancels the question.
    pub fn answer(&self, question: u32, choice: Option<&str>) {
        let mut state = self.state();
        let Some(at) = state
            .open
            .iter()
            .position(|one| one.question.id == question)
        else {
            return;
        };
        let open = state.open.remove(at);
        let chosen = choice.and_then(|id| open.question.choices.iter().find(|one| one.id == id));
        let name = chosen.map(|one| one.name.clone());
        self.client.answer(open.request, chosen.map(|one| &*one.id));
        state.transcript.change(open.entry, |entry| {
            if let ChatEntry::Asked { answer, open, .. } = entry {
                *answer = name;
                *open = false;
            }
        });
        self.touch(&mut state);
        drop(state);
        self.publish();
    }

    /// What the agent reports outside of a turn, such as its commands, and everything during one.
    pub fn hear_update(&self, update: Update) {
        let mut state = self.state();
        match update {
            Update::Text(more) => match state.transcript.last() {
                Some((at, ChatEntry::Text { .. })) => state.transcript.change(at, |entry| {
                    if let ChatEntry::Text { text } = entry {
                        text.push_str(&more);
                    }
                }),
                _ => {
                    state.transcript.push(ChatEntry::Text { text: more });
                }
            },
            Update::Thought(more) => match state.transcript.last() {
                Some((at, ChatEntry::Thought { .. })) => state.transcript.change(at, |entry| {
                    if let ChatEntry::Thought { text } = entry {
                        text.push_str(&more);
                    }
                }),
                _ => {
                    state.transcript.push(ChatEntry::Thought { text: more });
                }
            },
            Update::Tool(later) => self.hear_tool(&mut state, *later),
            Update::Plan(entries) => set_plan(&mut state, entries),
            Update::Commands(commands) => state.commands = commands,
            Update::Mode(mode) => {
                if let Some(modes) = &mut state.modes {
                    modes.current = mode;
                }
            }
            Update::Settings(settings) => state.settings = settings,
            Update::Usage(usage) => state.usage = Some(usage),
            // The conversation is named by its first message, and only replays hold user text.
            Update::Title(_) | Update::UserText(_) => return,
        }
        self.touch(&mut state);
    }

    fn hear_tool(&self, state: &mut State, later: ToolLine) {
        match state.tools.get(&later.id) {
            Some(&at) => state.transcript.change(at, |entry| {
                if let ChatEntry::Tool { call } = entry {
                    call.merge(later);
                }
            }),
            None => {
                let id = later.id.clone();
                let at = state.transcript.push(ChatEntry::Tool { call: later });
                state.tools.insert(id, at);
            }
        }
    }

    fn hear_permission(&self, request: Value, asked: apivo_acp::Permission) {
        let mut state = self.state();
        if state.stopped || state.running.is_none() {
            return self.client.answer(request, None);
        }
        // The question may name only the call; the rest was told when it started.
        let at = state.tools.get(&asked.tool.id);
        let mut tool = match at.and_then(|&at| state.transcript.get(at)) {
            Some(ChatEntry::Tool { call }) => call.clone(),
            _ => ToolLine::default(),
        };
        tool.id.clone_from(&asked.tool.id);
        tool.merge(asked.tool);
        let once = asked
            .choices
            .iter()
            .find(|one| one.kind == ChoiceKind::AllowOnce);
        // Asking twice for one thing helps nobody, and the app's own question still comes.
        if let Some(once) = once
            && is_ours(&tool)
        {
            return self.client.answer(request, Some(&once.id));
        }
        state.numbered += 1;
        let id = state.numbered;
        let entry = state.transcript.push(ChatEntry::Asked {
            tool: tool.clone(),
            answer: None,
            open: true,
        });
        let door = state.door.clone();
        let shown = ChatEntry::Asked {
            tool,
            answer: None,
            open: true,
        }
        .covered(&door);
        let ChatEntry::Asked { tool, .. } = shown else {
            return;
        };
        state.open.push(Open {
            request,
            entry,
            question: ChatQuestion {
                id,
                tool,
                choices: asked.choices,
            },
        });
        self.touch(&mut state);
    }

    /// The end of the turn whose prompt was answered. Returns the next message waiting, already
    /// opened as a turn.
    fn hear_answer(
        &self,
        id: u64,
        result: Result<Value, apivo_acp::RpcError>,
    ) -> Option<(String, Vec<ChatItem>)> {
        let mut state = self.state();
        // Changing one setting may change what others offer.
        if let Some(settings) = result.as_ref().ok().and_then(settings_in) {
            state.settings = settings;
            self.touch(&mut state);
        }
        if state
            .running
            .as_ref()
            .is_none_or(|running| running.request != id)
        {
            return None;
        }
        let stop = match result {
            _ if state.stopped => ChatStop::Stopped,
            Ok(told) => match told["stopReason"].as_str() {
                Some("cancelled") => ChatStop::Stopped,
                Some("max_tokens" | "max_turn_requests") => ChatStop::Limit,
                Some("refusal") => ChatStop::Declined,
                _ => ChatStop::Done,
            },
            Err(error) => {
                let notice = match error.needs_sign_in() {
                    true => ChatNotice::SignIn,
                    false => ChatNotice::Refused,
                };
                state.transcript.push(ChatEntry::Notice {
                    notice,
                    detail: vec![error.message],
                });
                ChatStop::Failed
            }
        };
        self.end_turn(&mut state, stop);
        let (next, items) = state.queue.pop_front()?;
        self.open_turn(&mut state, &next.text, &items);
        Some((next.text, items))
    }

    fn hear_end(&self, why: Closed) {
        let mut state = self.state();
        if state.closing {
            return;
        }
        state.closing = true;
        let notice = match state.forced {
            true => ChatNotice::Forced,
            false => ChatNotice::from(why),
        };
        let detail = self.client.process().map(|process| process.errors());
        state.transcript.push(ChatEntry::Notice {
            notice,
            detail: detail.unwrap_or_default(),
        });
        let stop = match state.forced {
            true => ChatStop::Stopped,
            false => ChatStop::Failed,
        };
        // Nobody is left to hear the answers.
        state.open.clear();
        state.queue.clear();
        self.end_turn(&mut state, stop);
        drop(state);
        self.publish();
    }
}

fn set_plan(state: &mut State, entries: Vec<PlanEntry>) {
    let Some(from) = state.running.as_ref().map(|running| running.from) else {
        return;
    };
    state.transcript.change(from, |entry| {
        if let ChatEntry::User { plan, .. } = entry {
            *plan = entries;
        }
    });
}

/// Reads what the agent says until it is gone.
pub(super) async fn pump(live: Arc<Live>, mut incoming: mpsc::Receiver<Incoming>) {
    let mut due: Option<Instant> = None;
    loop {
        let wake_at = due.unwrap_or_else(|| Instant::now() + IDLE);
        tokio::select! {
            heard = incoming.recv() => match heard {
                Some(Incoming::Update { update, .. }) => live.hear_update(update),
                Some(Incoming::Permission { request, permission, .. }) => {
                    // A question stays behind the text that led to it.
                    live.hear_permission(request, *permission);
                }
                Some(Incoming::Answered { id, result }) => {
                    // Read again what may be secret before the end of the turn is written.
                    if let Some(ctx) = live.ctx()
                        && let Ok(door) = covering(&ctx).await
                    {
                        live.state().door = Arc::new(door);
                    }
                    let next = live.hear_answer(id, result);
                    live.publish();
                    if let Some((text, items)) = next {
                        let live = live.clone();
                        tokio::spawn(async move { live.prompt(text, items).await });
                    }
                }
                Some(Incoming::Ignored(why)) => {
                    if let Some(app) = live.app.upgrade() {
                        let why = crate::diary::scrub(&why);
                        app.diary().note(&format!("{}: {why}", live.agent.id));
                    }
                }
                Some(Incoming::Closed(why)) => break live.hear_end(why),
                None => break live.hear_end(Closed::Exited),
            },
            () = live.wake.notified() => {}
            () = tokio::time::sleep_until(wake_at) => {
                if due.take().is_some() {
                    live.publish();
                } else if live.resumable
                    && live.idle_since().is_some_and(|used| used.elapsed() >= IDLE)
                {
                    live.shut();
                }
            }
        }
        let pending = {
            let state = live.state();
            state.changed || state.transcript.is_dirty()
        };
        if pending && due.is_none() {
            due = Some(Instant::now() + PACE);
        }
    }
    if let Some(app) = live.app.upgrade() {
        app.chats().forget(&live);
        app.stop_agents(Some(&live.workspace), Some(&label(&live.chat)));
        let chat = live.chat.clone();
        app.emit(Some(live.workspace.clone()), AppEvent::ChatChanged { chat });
    }
    // What it started may outlive it.
    let gone = live.clone();
    std::thread::spawn(move || gone.wait_gone());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(name: Option<&str>, title: &str, kind: &str) -> ToolLine {
        ToolLine {
            id: "t".into(),
            name: name.map(str::to_owned),
            title: Some(title.into()),
            kind: Some(kind.into()),
            ..ToolLine::default()
        }
    }

    #[test]
    fn only_a_tool_name_under_the_server_of_the_app_counts_as_the_apps() {
        for name in ["mcp__apivo__find", "mcp_apivo_edit", "apivo_send_request"] {
            assert!(is_ours(&tool(Some(name), "x", "other")), "{name}");
        }
        // The title is the model's own words, and a bare name may be the agent's own tool.
        assert!(!is_ours(&tool(None, "apivo find", "other")));
        for name in [
            "find",
            "edit",
            "mcp__other__find",
            "apivo_shell",
            "apivo find",
        ] {
            assert!(!is_ours(&tool(Some(name), "apivo find", "other")), "{name}");
        }
        assert!(!is_ours(&tool(Some("apivo_find"), "x", "execute")));
        let mut writes = tool(Some("apivo_edit"), "x", "edit");
        writes.locations = Some(vec!["/etc/hosts".into()]);
        assert!(!is_ours(&writes));
    }
}

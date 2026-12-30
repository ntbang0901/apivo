//! One agent process and the conversation it is having: what it says goes into the transcript, what
//! it asks goes to the user, and a turn always ends, also when the process does not.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use apivo_acp::{Choice, Client, Command, Modes, Setting, ToolLine, Usage};
use apivo_local::now;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::{sync::Notify, time::Instant};
use ts_rs::TS;

mod hearing;

pub(super) use hearing::pump;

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
        // An item edited twice is still one item to look at.
        let changed: HashSet<&str> = steps
            .iter()
            .filter(|step| step.done && step.kind != "send")
            .map(|step| &*step.item)
            .collect();
        Some((found.id, u32::try_from(changed.len()).unwrap_or(u32::MAX)))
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
}
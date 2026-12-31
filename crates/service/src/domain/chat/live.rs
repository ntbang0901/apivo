//! One agent process and the conversation it is having: what it says goes into the transcript, what
//! it asks goes to the user, and a turn always ends, also when the process does not.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU32, Ordering},
    },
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
    domain::agent::{Allowance, Covering, TurnLimits, covering},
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

/// A message that has not been sent yet, such as one typed while the agent was still working.
#[derive(Clone, Debug, Serialize, TS)]
pub(crate) struct ChatQueued {
    pub id: u32,
    pub text: String,
    pub items: Vec<ChatItem>,
    /// Set by the buttons that start a turn: how far it may go.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub limits: Option<TurnLimits>,
}

impl ChatQueued {
    pub fn new(text: String, items: Vec<ChatItem>, limits: Option<TurnLimits>) -> Self {
        let id = next_number();
        Self {
            id,
            text,
            items,
            limits,
        }
    }
}

/// Numbers questions and waiting messages, across conversations.
fn next_number() -> u32 {
    static LAST: AtomicU32 = AtomicU32::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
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
    /// Of the last turn started. It holds until the next one, so a late call is still held.
    allowance: Option<Arc<Allowance>>,
    queue: VecDeque<ChatQueued>,
    open: Vec<Open>,
    /// Where each tool call is in the transcript.
    tools: HashMap<String, usize>,
    pub modes: Option<Modes>,
    pub settings: Vec<Setting>,
    pub commands: Vec<Command>,
    pub usage: Option<Usage>,
    /// Which turn this is, so each has its own line of Agent activity.
    turns: u32,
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

/// Puts the limits of the message being answered in force.
fn hold(state: &mut State, message: &ChatQueued) {
    let limits = message.limits.clone();
    state.allowance = limits.map(|limits| Arc::new(Allowance::new(limits)));
}

/// What the names the panel gives its conversations elsewhere in the app start with.
pub(super) const LABEL: &str = "chat:";

/// What a turn is called in the journal of agents.
pub(super) fn journal(chat: &str, turn: u32) -> String {
    format!("{LABEL}{chat}:{turn}")
}

/// What the jobs of one conversation are filed under.
pub(super) fn label(chat: &str) -> String {
    format!("{LABEL}{chat}")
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
                allowance: None,
                queue: VecDeque::new(),
                open: vec![],
                tools: HashMap::new(),
                modes: start.modes,
                settings: start.settings,
                commands: start.commands,
                usage: None,
                turns: start.turns,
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

    /// On its way out: it takes no more messages, though the process may still be there.
    pub fn is_closing(&self) -> bool {
        self.state().closing
    }

    /// What the turn under way is journalled under, whether the user stopped it, and its limits.
    pub fn turn(&self) -> (String, bool, Option<Arc<Allowance>>) {
        let state = self.state();
        let journal = journal(&self.chat, state.turns);
        (journal, state.stopped, state.allowance.clone())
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
            queue: state.queue.iter().cloned().collect(),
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

    /// Takes a message: sends it now, or after the turns ahead of it. Gives it back when the process is
    /// on its way out.
    pub async fn send(&self, message: ChatQueued) -> Result<(), ChatQueued> {
        {
            let mut state = self.state();
            if state.closing {
                return Err(message);
            }
            state.used = Instant::now();
            if state.running.is_some() {
                state.queue.push_back(message);
                self.touch(&mut state);
                drop(state);
                self.publish();
                return Ok(());
            }
            self.open_turn(&mut state, &message);
        }
        self.publish();
        self.prompt(message).await;
        Ok(())
    }

    fn open_turn(&self, state: &mut State, message: &ChatQueued) {
        let from = state.transcript.push(ChatEntry::User {
            text: message.text.clone(),
            items: message.items.clone(),
            plan: vec![],
            limits: message.limits.clone(),
        });
        self.mark_running(state, from);
        hold(state, message);
    }

    /// The next message waiting, already opened as a turn.
    fn next_turn(&self, state: &mut State) -> Option<ChatQueued> {
        let next = state.queue.pop_front()?;
        self.open_turn(state, &next);
        Some(next)
    }

    /// Opens the turn of a message recorded at `from` while the process was starting.
    pub fn open_recorded(&self, from: usize) {
        self.mark_running(&mut self.state(), from);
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

    /// Takes messages typed while the process was starting for nothing in particular.
    pub async fn take_later(&self, later: Vec<ChatQueued>) {
        for message in later {
            if let Err(message) = self.send(message).await {
                self.set_aside(vec![message]);
            }
        }
    }

    /// Sends the message whose turn is open, then those typed since.
    pub async fn begin(&self, message: ChatQueued, later: Vec<ChatQueued>) {
        {
            let mut state = self.state();
            hold(&mut state, &message);
            state.queue.extend(later);
        }
        self.publish();
        self.prompt(message).await;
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

    /// Sends the message of the turn just opened, and the next one when that turn ended right here.
    async fn prompt(&self, message: ChatQueued) {
        let mut next = Some(message);
        while let Some(message) = next {
            next = self.prompt_one(&message).await;
            self.publish();
        }
    }

    async fn prompt_one(&self, message: &ChatQueued) -> Option<ChatQueued> {
        let written = match self.ctx() {
            Some(ctx) => {
                let door = covering(&ctx).await;
                if let Ok(door) = door {
                    self.state().door = Arc::new(door);
                }
                prompt::written(&ctx, &message.text, &message.items).await
            }
            None => Err(crate::ApiError::refused("the workspace was closed")),
        };
        let mut state = self.state();
        if state.closing {
            return None;
        }
        if state.stopped {
            self.end_turn(&mut state, ChatStop::Stopped);
            return self.next_turn(&mut state);
        }
        match written {
            Ok(written) => {
                let id = self.client.prompt(&self.session, &written);
                if let Some(running) = &mut state.running {
                    running.request = id;
                }
                None
            }
            Err(error) => {
                state.transcript.push(ChatEntry::Notice {
                    notice: ChatNotice::Refused,
                    detail: vec![error.message],
                });
                self.end_turn(&mut state, ChatStop::Failed);
                self.next_turn(&mut state)
            }
        }
    }

    /// Closes what is open and records what the turn changed.
    fn end_turn(&self, state: &mut State, stop: ChatStop) {
        let Some(running) = state.running.take() else {
            return;
        };
        state.stopping_since = None;
        state.used = Instant::now();
        self.cancel_questions(state);
        let calls: Vec<usize> = state.tools.values().copied().collect();
        for at in calls {
            let went_well = stop == ChatStop::Done;
            state.transcript.change(at, |entry| entry.close(went_well));
        }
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
            state
                .transcript
                .change(open.entry, |entry| entry.close(false));
        }
    }

    /// Stops the turn: the app's own work for it ends at once, and the agent is told to. Returns the
    /// messages that were waiting, for the user to keep or send again.
    pub fn stop(&self) -> Vec<ChatQueued> {
        let mut state = self.state();
        let waiting = state.queue.drain(..).collect();
        if state.running.is_some() {
            state.stopped = true;
            state.stopping_since = Some(now());
            self.cancel_questions(&mut state);
            self.client.cancel(&self.session);
            self.stop_calls();
        }
        self.touch(&mut state);
        drop(state);
        self.publish();
        waiting
    }

    /// Ends what its calls into the app are doing.
    fn stop_calls(&self) {
        if let Some(app) = self.app.upgrade() {
            app.stop_agents(Some(&self.workspace), Some(&label(&self.chat)));
        }
    }

    /// Keeps messages this process will not take, for the user to have back.
    fn set_aside(&self, waiting: Vec<ChatQueued>) {
        if let Some(app) = self.app.upgrade() {
            app.chats().set_aside(&self.chat, waiting);
        }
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
        self.set_aside(state.queue.drain(..).collect());
        if state.running.is_some() {
            state.stopped = true;
            self.end_turn(&mut state, ChatStop::Stopped);
        }
        drop(state);
        self.stop_calls();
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
        state.queue.retain(|one| one.id != id);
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

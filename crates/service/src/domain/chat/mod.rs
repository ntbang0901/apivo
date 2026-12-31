//! The chat with a coding agent: which agents are here, the conversations, and the running processes.

mod agents;
mod entries;
mod live;
mod prompt;
mod routes;
mod start;
mod starting;

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

use apivo_local::now;

use self::{
    live::{ChatQueued, Live},
    starting::Starting,
};
use crate::{
    App, AppEvent,
    domain::{agent::Allowance, command_line::search_path},
    space::lock,
};

pub(crate) use routes::routes;

/// Agents running at once; each is a whole process with its own model client.
const AT_ONCE: usize = 3;

#[derive(Default)]
pub(crate) struct Hub {
    live: Mutex<HashMap<String, Arc<Live>>>,
    /// Chats whose process is being started.
    starting: Mutex<HashMap<String, Arc<Starting>>>,
    /// Messages that were waiting when their process ended, until the user takes them back.
    unsent: Mutex<HashMap<String, Vec<ChatQueued>>>,
    /// Held while starting, so the limit and "one process a chat" hold.
    order: tokio::sync::Mutex<()>,
    /// The terminal's `PATH`, asked once until the user looks for agents again.
    path: tokio::sync::Mutex<Option<Vec<PathBuf>>>,
    fake: OnceLock<PathBuf>,
    given_path: OnceLock<Vec<PathBuf>>,
    /// How long a process nobody talks to is kept, when not the usual.
    idle: OnceLock<Duration>,
    manifest: OnceLock<(String, String)>,
}

/// A conversation's calls into the app, told apart by the code its process was given.
pub(crate) struct ChatCaller {
    /// What its jobs are filed under.
    pub label: String,
    /// What the turn under way is called in the journal of agents.
    pub journal: String,
    pub name: &'static str,
    pub stopped: bool,
    pub allowance: Option<Arc<Allowance>>,
}

/// Whether a session is named like those of the chat panel, which only a running one may be.
pub(crate) fn is_reserved(session: &str) -> bool {
    session.starts_with(start::CODE) || session.starts_with(live::LABEL)
}

impl Hub {
    pub fn caller(&self, code: &str) -> Option<ChatCaller> {
        let live = self.all().into_iter().find(|live| live.code == code)?;
        let (journal, stopped, allowance) = live.turn();
        Some(ChatCaller {
            label: live::label(&live.chat),
            journal,
            name: live.agent.name,
            stopped,
            allowance,
        })
    }

    /// The process of a conversation, unless it is on its way out.
    fn live(&self, chat: &str) -> Option<Arc<Live>> {
        let live = lock(&self.live).get(chat).cloned();
        live.filter(|live| !live.is_closing())
    }

    fn all(&self) -> Vec<Arc<Live>> {
        lock(&self.live).values().cloned().collect()
    }

    /// Drops a process that ended, unless another has taken its place.
    fn forget(&self, gone: &Arc<Live>) {
        let mut live = lock(&self.live);
        if live
            .get(&gone.chat)
            .is_some_and(|one| Arc::ptr_eq(one, gone))
        {
            live.remove(&gone.chat);
        }
    }

    fn take(&self, chat: &str) -> Option<Arc<Live>> {
        lock(&self.live).remove(chat)
    }

    fn set_aside(&self, chat: &str, waiting: Vec<ChatQueued>) {
        if !waiting.is_empty() {
            let mut unsent = lock(&self.unsent);
            unsent.entry(chat.to_owned()).or_default().extend(waiting);
        }
    }

    fn take_unsent(&self, chat: &str) -> Vec<ChatQueued> {
        lock(&self.unsent).remove(chat).unwrap_or_default()
    }
}

impl App {
    /// Runs `program` in place of every agent. For tests; only the first call counts.
    pub fn use_fake_agent(&self, program: PathBuf) {
        let _ = self.chats().fake.set(program);
    }

    /// So tests need not wait as long as a real agent is kept. Only the first call counts.
    pub fn use_agent_idle(&self, idle: Duration) {
        let _ = self.chats().idle.set(idle);
    }

    /// Looks for agents on this `PATH` in place of the terminal's. For tests.
    pub fn use_agent_path(&self, path: Vec<PathBuf>) {
        let _ = self.chats().given_path.set(path);
    }

    /// Installs the Codex bridge from this package and lock. For tests.
    pub fn use_bridge_manifest(&self, package: String, lock: String) {
        let _ = self.chats().manifest.set((package, lock));
    }

    pub(crate) fn fake_agent(&self) -> Option<PathBuf> {
        self.chats().fake.get().cloned()
    }

    pub(crate) fn bridge_manifest(&self) -> (String, String) {
        let given = self.chats().manifest.get().cloned();
        given.unwrap_or_else(agents::manifest)
    }

    async fn agent_path(&self, again: bool) -> Vec<PathBuf> {
        if let Some(given) = self.chats().given_path.get() {
            return given.clone();
        }
        let mut known = self.chats().path.lock().await;
        match (&*known, again) {
            (Some(path), false) => path.clone(),
            _ => {
                let shell = self.shell().clone();
                let asked = tokio::task::spawn_blocking(move || search_path(&shell)).await;
                let path = asked.unwrap_or_default();
                *known = Some(path.clone());
                path
            }
        }
    }

    /// Ends the agent of one chat, or of every chat of a workspace, without waiting.
    pub(crate) fn close_chats(&self, workspace: Option<&str>) {
        self.chats().call_off_all(workspace);
        for live in self.chats().all() {
            if workspace.is_none_or(|id| live.workspace == id) {
                self.chats().forget(&live);
                live.shut();
            }
        }
    }

    /// Drops conversations past their keep time, and those removed long enough ago to be undone.
    pub(crate) fn purge_chats(&self) {
        const DAY: i64 = 24 * 60 * 60 * 1000;
        let keep = i64::from(self.settings().agents.keep_days);
        let before = match keep {
            0 => 0,
            days => now() - days * DAY,
        };
        if let Err(error) = self.db().purge_chats(before, now() - DAY) {
            self.diary().note(&format!("chats not purged: {error}"));
        }
    }

    /// Ends every agent and waits for it, for when this process is about to exit.
    pub fn end_agents(&self) {
        self.chats().call_off_all(None);
        self.chats().wait_called_off();
        let all = self.chats().all();
        for live in &all {
            self.chats().forget(live);
            live.close();
        }
        let waits: Vec<_> = all
            .into_iter()
            .map(|live| std::thread::spawn(move || live.wait_gone()))
            .collect();
        for wait in waits {
            let _ = wait.join();
        }
    }

    fn chat_changed(&self, workspace: &str, chat: &str) {
        let chat = chat.to_owned();
        self.emit(Some(workspace.to_owned()), AppEvent::ChatChanged { chat });
    }
}

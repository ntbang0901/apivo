//! Processes being started. That can take as long as a minute, during which the user types on, stops it,
//! or leaves the workspace.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use tokio::sync::Notify;

use super::{
    Hub,
    live::{ChatQueued, Live},
};
use crate::{App, space::lock};

pub(super) struct Starting {
    workspace: String,
    is_off: AtomicBool,
    wake: Notify,
    /// Messages typed since, sent once the process runs.
    queue: Mutex<Vec<ChatQueued>>,
}

impl Starting {
    fn call_off(&self) {
        self.is_off.store(true, Ordering::Relaxed);
        self.wake.notify_one();
    }

    pub async fn called_off(&self) {
        while !self.is_off.load(Ordering::Relaxed) {
            self.wake.notified().await;
        }
    }
}

/// Holds the place of a process being started, and gives it up however that goes.
pub(super) struct Place {
    app: App,
    pub chat: String,
    pub starting: Arc<Starting>,
}

impl Place {
    /// `None` when the process of this conversation is already being started.
    pub fn take(app: &App, workspace: &str, chat: &str) -> Option<Self> {
        let mut all = lock(&app.chats().starting);
        if all.contains_key(chat) {
            return None;
        }
        let starting = Arc::new(Starting {
            workspace: workspace.into(),
            is_off: AtomicBool::new(false),
            wake: Notify::new(),
            queue: Mutex::default(),
        });
        all.insert(chat.into(), starting.clone());
        Some(Self {
            app: app.clone(),
            chat: chat.into(),
            starting,
        })
    }

    /// Makes the process the one of its conversation, unless nobody wants it any more: the workspace was
    /// closed, agents were turned off, or the user stopped it. Then dropping it ends it.
    pub fn fill(&self, live: &Arc<Live>) -> bool {
        // Held, so whoever calls it off either finds the process or is seen here.
        let _all = lock(&self.app.chats().starting);
        let is_wanted = !self.starting.is_off.load(Ordering::Relaxed)
            && self.app.settings().agents.enabled
            && self.app.space(&live.workspace).is_some();
        if is_wanted {
            lock(&self.app.chats().live).insert(self.chat.clone(), live.clone());
        }
        is_wanted
    }

    /// Ends the start and returns what was typed meanwhile.
    pub fn finish(&self) -> Vec<ChatQueued> {
        let mut all = lock(&self.app.chats().starting);
        if all
            .get(&self.chat)
            .is_some_and(|one| Arc::ptr_eq(one, &self.starting))
        {
            all.remove(&self.chat);
        }
        std::mem::take(&mut *lock(&self.starting.queue))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let left = self.finish();
        self.app.chats().set_aside(&self.chat, left);
        self.app.chat_changed(&self.starting.workspace, &self.chat);
    }
}

impl Hub {
    pub fn is_starting(&self, chat: &str) -> bool {
        lock(&self.starting).contains_key(chat)
    }

    /// Lets a message wait for the process being started. Gives it back when none is.
    pub fn wait_for_start(&self, chat: &str, message: ChatQueued) -> Result<(), ChatQueued> {
        let all = lock(&self.starting);
        let Some(starting) = all.get(chat) else {
            return Err(message);
        };
        lock(&starting.queue).push(message);
        Ok(())
    }

    /// Everything of a conversation that no process has taken yet.
    pub fn waiting(&self, chat: &str) -> Vec<ChatQueued> {
        let starting = lock(&self.starting).get(chat).cloned();
        let mut waiting = lock(&self.unsent).get(chat).cloned().unwrap_or_default();
        if let Some(starting) = starting {
            waiting.extend(lock(&starting.queue).iter().cloned());
        }
        waiting
    }

    pub fn drop_waiting(&self, chat: &str, id: u32) {
        let starting = lock(&self.starting).get(chat).cloned();
        if let Some(starting) = starting {
            lock(&starting.queue).retain(|one| one.id != id);
        }
        if let Some(unsent) = lock(&self.unsent).get_mut(chat) {
            unsent.retain(|one| one.id != id);
        }
    }

    /// Returns what was typed since it began.
    pub fn call_off(&self, chat: &str) -> Vec<ChatQueued> {
        let starting = lock(&self.starting).get(chat).cloned();
        let Some(starting) = starting else {
            return vec![];
        };
        starting.call_off();
        std::mem::take(&mut *lock(&starting.queue))
    }

    /// Calls off every start of a workspace, or of all.
    pub fn call_off_all(&self, workspace: Option<&str>) {
        for starting in lock(&self.starting).values() {
            if workspace.is_none_or(|id| starting.workspace == id) {
                starting.call_off();
            }
        }
    }

    /// Blocks until what was called off is gone, for when this process is about to exit.
    pub fn wait_called_off(&self) {
        let since = Instant::now();
        while !lock(&self.starting).is_empty() && since.elapsed() < Duration::from_secs(1) {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

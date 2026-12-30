//! What the agent says and asks, taken in until its process is gone.

use std::sync::Arc;

use apivo_acp::{ChoiceKind, Closed, Incoming, PlanEntry, ToolLine, Update, settings_in};
use apivo_agent::tools;
use serde_json::Value;
use tokio::{sync::mpsc, time::Instant};

use super::{
    super::entries::{ChatEntry, ChatNotice, ChatStop},
    ChatQuestion, ChatQueued, IDLE, Live, Open, PACE, State, next_number,
};
use crate::{AppEvent, domain::agent::covering};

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

/// Whether the agent asks about a tool of this app, which the app's own permissions still guard.
fn is_ours(tool: &ToolLine) -> bool {
    let Some(name) = &tool.name else { return false };
    let called = OURS.iter().find_map(|prefix| name.strip_prefix(prefix));
    let known = called.is_some_and(|called| tools::all().iter().any(|one| one.name == called));
    let runs = tool.kind.as_deref() == Some("execute");
    let touches = tool.locations.as_ref().is_some_and(|all| !all.is_empty());
    known && !runs && !touches
}

impl Live {
    /// What the agent reports outside of a turn, such as its commands, and everything during one.
    pub fn hear_update(&self, update: Update) {
        let mut state = self.state();
        if state.closing {
            // The conversation may already belong to the next process.
            return;
        }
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
                let mut call = later;
                // What the protocol takes a call without one as.
                call.status.get_or_insert_with(|| "pending".into());
                let at = state.transcript.push(ChatEntry::Tool { call });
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
                id: next_number(),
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
    ) -> Option<ChatQueued> {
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
        self.next_turn(&mut state)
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
        self.set_aside(state.queue.drain(..).collect());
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
pub(in crate::domain::chat) async fn pump(live: Arc<Live>, mut incoming: mpsc::Receiver<Incoming>) {
    let given = live
        .app
        .upgrade()
        .and_then(|app| app.chats().idle.get().copied());
    let kept = given.unwrap_or(IDLE);
    let mut due: Option<Instant> = None;
    loop {
        let wake_at = due.unwrap_or_else(|| Instant::now() + kept);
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
                    if let Some(message) = next {
                        let live = live.clone();
                        tokio::spawn(async move { live.prompt(message).await });
                    }
                }
                Some(Incoming::Ignored(why)) => {
                    if let Some(app) = live.app.upgrade() {
                        // An agent may print anything, a secret of the workspace included.
                        let door = live.state().door.clone();
                        let why = crate::diary::scrub(&door.text(&why));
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
                    && live.idle_since().is_some_and(|used| used.elapsed() >= kept)
                {
                    // Forgotten first, so a message arriving meanwhile starts the next one.
                    if let Some(app) = live.app.upgrade() {
                        app.chats().forget(&live);
                    }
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
        // Calls of the process that took over, if any, go under the same name.
        if app.chats().live(&live.chat).is_none() {
            live.stop_calls();
        }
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

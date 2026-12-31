//! What a conversation is made of, as it is kept and shown. Known secrets are covered before anything
//! is written.

use apivo_acp::{PlanEntry, ToolLine};
use apivo_local::ChatLine;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    App,
    domain::agent::{Covering, TurnLimits},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ChatItemKind {
    Request,
    Folder,
    Collection,
    Environment,
    /// A past send, by the ID `read_result` takes.
    Send,
    Run,
    /// Two machines' versions of an item, by the ID of the question.
    Conflict,
}

/// Something attached to a message. The agent gets the ID and the name and reads it itself, so it
/// always comes through the door that covers secrets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub(crate) struct ChatItem {
    pub kind: ChatItemKind,
    pub id: String,
    pub name: String,
}

impl From<apivo_acp::Closed> for ChatNotice {
    fn from(why: apivo_acp::Closed) -> Self {
        match why {
            apivo_acp::Closed::Exited => Self::Exited,
            apivo_acp::Closed::TooLong => Self::TooLong,
            apivo_acp::Closed::TooFast => Self::TooFast,
            apivo_acp::Closed::NotProtocol => Self::NotProtocol,
        }
    }
}

/// Why a conversation could not go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ChatNotice {
    /// The agent's process ended.
    Exited,
    TooLong,
    TooFast,
    NotProtocol,
    Version,
    /// It did not answer in time.
    Silent,
    /// It answered with an error.
    Refused,
    SignIn,
    StartFailed,
    /// The agent cannot open the earlier conversation again, or lost it.
    Gone,
    /// The user ended its process.
    Forced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ChatStop {
    Done,
    Stopped,
    /// It ran out of tokens or of steps.
    Limit,
    /// The model would not answer.
    Declined,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum ChatEntry {
    User {
        text: String,
        items: Vec<ChatItem>,
        /// The agent's task list for this turn, as last told.
        plan: Vec<PlanEntry>,
        /// How far the turn may go, when a button of the app started it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        limits: Option<TurnLimits>,
    },
    Text {
        text: String,
    },
    Thought {
        text: String,
    },
    Tool {
        call: ToolLine,
    },
    /// The agent's own question, about something the app does not control, and what was answered.
    Asked {
        tool: ToolLine,
        /// The choice taken, by its name. `None` while open or when cancelled.
        answer: Option<String>,
        open: bool,
    },
    Notice {
        notice: ChatNotice,
        /// The agent's or the system's words, for the details.
        detail: Vec<String>,
    },
    /// The end of a turn.
    End {
        stop: ChatStop,
        /// The line of Agent activity holding what the turn changed.
        #[ts(type = "number | null")]
        turn: Option<i64>,
        changed: u32,
    },
}

/// Characters kept of what a call gave back. The rest is never shown, and a response can be megabytes.
const RESULT: usize = 20_000;

fn start_of(text: String) -> String {
    match text.char_indices().nth(RESULT) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

fn result(value: serde_json::Value) -> serde_json::Value {
    let text = match &value {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    match text.chars().nth(RESULT) {
        Some(_) => serde_json::Value::String(start_of(text)),
        None => value,
    }
}

fn cover_tool(tool: &ToolLine, door: &Covering) -> ToolLine {
    let mut tool = tool.clone();
    tool.title = tool.title.map(|text| door.text(&text));
    // What a call was given and gave back may come from a server or from a file the agent read.
    tool.input = tool.input.map(|value| door.json(value));
    // Cut only once covered, or the cut could go through a secret and leave half of it readable.
    tool.output = tool.output.map(|value| result(door.json(value)));
    tool.locations = tool
        .locations
        .map(|all| all.iter().map(|one| door.text(one)).collect());
    tool.content = tool.content.map(|all| {
        all.into_iter()
            .map(|content| match content {
                apivo_acp::Content::Text { text } => apivo_acp::Content::Text {
                    text: start_of(door.server(&text)),
                },
                apivo_acp::Content::Diff {
                    path,
                    before,
                    after,
                } => apivo_acp::Content::Diff {
                    path: door.text(&path),
                    before: before.map(|text| door.text(&text)),
                    after: door.text(&after),
                },
            })
            .collect()
    });
    tool
}

/// The words an agent uses for a call that is over.
const OVER: [&str; 2] = ["completed", "failed"];

impl ChatEntry {
    /// Closes a call the agent will say no more about, or a question nobody can answer any more. How a
    /// call went is unknown when the turn ended well.
    pub fn close(&mut self, went_well: bool) {
        match self {
            Self::Tool { call }
                if !call
                    .status
                    .as_deref()
                    .is_some_and(|one| OVER.contains(&one)) =>
            {
                call.status = (!went_well).then(|| "failed".into());
            }
            Self::Asked { open, .. } => *open = false,
            _ => {}
        }
    }

    pub fn covered(&self, door: &Covering) -> Self {
        match self {
            Self::User {
                text,
                items,
                plan,
                limits,
            } => Self::User {
                limits: limits.clone(),
                text: door.text(text),
                items: items
                    .iter()
                    .map(|item| ChatItem {
                        name: door.text(&item.name),
                        ..item.clone()
                    })
                    .collect(),
                plan: plan
                    .iter()
                    .map(|one| PlanEntry {
                        content: door.text(&one.content),
                        status: one.status.clone(),
                    })
                    .collect(),
            },
            Self::Text { text } => Self::Text {
                text: door.text(text),
            },
            Self::Thought { text } => Self::Thought {
                text: door.text(text),
            },
            Self::Tool { call } => Self::Tool {
                call: cover_tool(call, door),
            },
            Self::Asked { tool, answer, open } => Self::Asked {
                tool: cover_tool(tool, door),
                answer: answer.as_deref().map(|name| door.text(name)),
                open: *open,
            },
            Self::Notice { notice, detail } => Self::Notice {
                notice: *notice,
                detail: detail.iter().map(|line| door.server(line)).collect(),
            },
            Self::End {
                stop,
                turn,
                changed,
            } => Self::End {
                stop: *stop,
                turn: *turn,
                changed: *changed,
            },
        }
    }
}

struct Held {
    seq: i64,
    entry: ChatEntry,
    dirty: bool,
}

/// The part of a conversation a running agent is adding to. What was written before stays on disk.
pub(crate) struct Transcript {
    chat: String,
    seq: i64,
    rev: i64,
    held: Vec<Held>,
}

impl Transcript {
    pub fn open(app: &App, chat: &str) -> Result<Self, crate::ApiError> {
        let (seq, rev) = app.db().chat_end(chat)?;
        Ok(Self {
            chat: chat.into(),
            seq,
            rev,
            held: vec![],
        })
    }

    /// Returns where it is, for changing it later.
    pub fn push(&mut self, entry: ChatEntry) -> usize {
        self.seq += 1;
        self.held.push(Held {
            seq: self.seq,
            entry,
            dirty: true,
        });
        self.held.len() - 1
    }

    pub fn get(&self, at: usize) -> Option<&ChatEntry> {
        self.held.get(at).map(|held| &held.entry)
    }

    pub fn change(&mut self, at: usize, change: impl FnOnce(&mut ChatEntry)) {
        if let Some(held) = self.held.get_mut(at) {
            change(&mut held.entry);
            held.dirty = true;
        }
    }

    /// The last entry, when it is text of the same kind still being written.
    pub fn last(&self) -> Option<(usize, &ChatEntry)> {
        self.held
            .last()
            .map(|held| (self.held.len() - 1, &held.entry))
    }

    /// Writes again from `at` on, after more secrets may have become known.
    pub fn touch_from(&mut self, at: usize) {
        for held in self.held.iter_mut().skip(at) {
            held.dirty = true;
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.held.iter().any(|held| held.dirty)
    }

    /// Writes what changed, covered. `false` when nothing did.
    pub fn flush(&mut self, app: &App, door: &Covering) -> bool {
        let mut wrote = false;
        for held in self.held.iter_mut().filter(|held| held.dirty) {
            held.dirty = false;
            self.rev += 1;
            let body = serde_json::to_string(&held.entry.covered(door));
            let line = ChatLine {
                seq: held.seq,
                rev: self.rev,
                body: body.unwrap_or_default(),
            };
            match app.db().put_chat_line(&self.chat, &line) {
                Ok(()) => wrote = true,
                // Removed meanwhile, or the disk is full: the screen keeps the last written state.
                Err(error) => app.diary().note(&format!("chat not saved: {error}")),
            }
        }
        wrote
    }
}

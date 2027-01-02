//! AI agents working on a workspace: their tools, what they may do, what they did and how to take it
//! back. Both doors, the socket of the running app and `apivo mcp` on its own, come through
//! [`App::call_tool`].

mod access;
mod addresses;
mod connect;
mod edit;
pub(crate) mod gate;
mod limits;
mod look;
mod moves;
mod outward;
mod pages;
mod panel;
mod permit;
mod reach;
mod replace;
mod results;
mod run;
mod scripts;
mod seal;
mod send;
mod settings_tool;
mod spec_tool;
mod tests_tool;
mod turn;
mod undo;
mod variables;
mod write;

use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64},
    },
};

use apivo_agent::{
    policy::{Access, Ceiling, is_safe},
    wire,
};

pub use apivo_agent::wire::{Call, Caller, Outcome};
pub use gate::socket_path;
pub(crate) use limits::{Allowance, TurnLimits};
pub(crate) use permit::{AgentAction, describe_unanswered};
pub use permit::{AgentClient, Consent};
pub(crate) use reach::{record_reached, record_user_send};
pub(crate) use scripts::{Changed, adds_any_of, follow_draft, follow_scripts, unreviewed};
pub(crate) use seal::{download_guard, seal_for, seal_for_run};

use crate::{ApiError, ctx::Ctx, route::Route, space::lock};

/// What covers every known secret in whatever leaves for, or comes from, an agent.
pub(crate) struct Covering(outward::Outward);

/// The secrets known now; taken again after work that may have learned new ones.
pub(crate) async fn covering(ctx: &Ctx) -> Result<Covering, ApiError> {
    Ok(Covering(outward::Outward::new(ctx).await?))
}

impl Covering {
    /// Covers known secrets and leaves the rest as written.
    pub fn text(&self, text: &str) -> String {
        self.0.text(text)
    }

    /// For content a server sent: also covers fields named like a secret.
    pub fn server(&self, text: &str) -> String {
        self.0.server(text)
    }

    pub fn json(&self, value: serde_json::Value) -> serde_json::Value {
        self.0.value(value)
    }
}

/// Who a call is made for, and how far they may go.
pub(crate) struct Seat {
    pub by: wire::Caller,
    pub session: String,
    /// Where the journal of this call goes.
    pub turn: i64,
    pub access: Access,
    pub ceiling: Ceiling,
    /// Asks through the agent's own window, when the app is closed.
    pub client: Option<Arc<dyn AgentClient>>,
    /// Set while a question is open, so the caller hears the difference from slow work.
    pub waiting: Arc<AtomicBool>,
    /// Set for a turn started from one of the app's buttons.
    pub allowance: Option<Arc<Allowance>>,
    /// Lines telling a patient client how far the work is.
    pub progress: Option<tokio::sync::mpsc::UnboundedSender<String>>,
    /// Methods that change data and the addresses they may go to in this call, as the user agreed.
    approved: Arc<Mutex<HashSet<(String, String)>>>,
}

impl Seat {
    /// The user acting from the panel, who needs no permission.
    pub fn person(name: &str, turn: i64) -> Self {
        Self {
            by: wire::Caller {
                name: name.into(),
                program: String::new(),
            },
            session: String::new(),
            turn,
            access: Access::Edit,
            ceiling: Ceiling::default(),
            client: None,
            waiting: Arc::default(),
            allowance: None,
            progress: None,
            approved: Arc::default(),
        }
    }

    pub fn approve(&self, method: &str, origin: &str) {
        let one = (method.to_ascii_uppercase(), origin.to_owned());
        lock(&self.approved).insert(one);
    }

    pub fn approves(&self, method: &str, origin: &str) -> bool {
        let one = (method.to_ascii_uppercase(), origin.to_owned());
        is_safe(method) || lock(&self.approved).contains(&one)
    }

    /// The same agent, with nothing left to ask through.
    pub fn renamed(&self, by: &str, turn: i64) -> Self {
        Self {
            by: wire::Caller {
                name: by.into(),
                program: self.by.program.clone(),
            },
            session: self.session.clone(),
            turn,
            access: self.access,
            ceiling: self.ceiling.clone(),
            client: self.client.clone(),
            waiting: self.waiting.clone(),
            allowance: self.allowance.clone(),
            progress: None,
            approved: self.approved.clone(),
        }
    }
}

/// What the app remembers about agents while it runs.
#[derive(Default)]
pub(crate) struct Hub {
    /// "Allow for this turn" answers, by turn and by what was allowed.
    granted: Mutex<HashSet<(i64, String)>>,
    jobs: Mutex<HashMap<String, run::Job>>,
    results: Mutex<results::Kept>,
    /// Items agents changed that the user has not opened since, by workspace.
    touched: Mutex<HashMap<String, HashSet<String>>>,
    last: AtomicU64,
    /// Held while asking to connect, so calls arriving together show one question.
    connecting: tokio::sync::Mutex<()>,
    /// Held while taking a turn back.
    undoing: tokio::sync::Mutex<()>,
    #[cfg_attr(not(unix), allow(dead_code))]
    gate: Mutex<Option<tokio::task::AbortHandle>>,
    /// Wakes the gate when settings change. Not an event subscription, which would count as a window
    /// able to answer questions.
    pub(crate) settings_changed: tokio::sync::watch::Sender<()>,
    /// How long a caller waits, when not the usual.
    pub(crate) wait: std::sync::OnceLock<std::time::Duration>,
}

pub(crate) fn routes() -> Vec<Route> {
    let mut all = panel::routes();
    all.extend(access::routes());
    all
}

//! Questions waiting for the user in the middle of a send: unlock the vault, let a script use the
//! vault or read another host's cookies, or fill in a question of a request sent on behalf.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::{
        Arc, Mutex, OnceLock, Weak,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use apivo_keystore::Step;
use apivo_runner::{Listener, Reveal};
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;
use ts_rs::TS;

use crate::{
    ApiError, App, AppEvent,
    ctx::Ctx,
    domain::{
        agent::{AgentAction, describe_unanswered},
        cookies::CookieReplies,
        keystore,
        request::{questions::Asked, report::ScriptPhase},
        vault::VaultReplies,
    },
    route::{Nothing, Route},
    space::lock,
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("asks.list", waiting),
        Route::new("asks.answer", answer),
    ]
}

/// What the user already answered during a send or run, so it is not asked again. Shared by every
/// collection of the run and every request sent on behalf.
#[derive(Clone, Default)]
pub(crate) struct Replies {
    /// The run that is asking. Empty for a send.
    pub run: Arc<OnceLock<i64>>,
    pub vault: VaultReplies,
    pub cookies: CookieReplies,
    /// Answers for requests sent on behalf. `None` means the user refused to answer.
    pub filled: Arc<tokio::sync::Mutex<HashMap<String, Option<String>>>>,
    pub overheard: Overheard,
}

impl Replies {
    /// For the send of this name, so external store console lines group with it.
    pub fn of_send(send: &str) -> Self {
        let replies = Self::default();
        let _ = replies.vault.outside.send.set(send.to_owned());
        replies
    }
}

/// Secrets used by requests sent on behalf. A server may echo them in the waiting request's
/// response, so whoever records that result must know to mask them.
#[derive(Clone, Default)]
pub(crate) struct Overheard(Arc<Mutex<Heard>>);

#[derive(Default)]
struct Heard {
    secrets: BTreeSet<String>,
    listeners: Vec<Weak<dyn Listener>>,
}

impl Overheard {
    /// From now `listener` hears every such secret, earlier ones included.
    pub fn join(&self, listener: Arc<dyn Listener>) {
        let known = {
            let mut heard = lock(&self.0);
            heard.listeners.push(Arc::downgrade(&listener));
            heard.secrets.clone()
        };
        for secret in &known {
            listener.reveal(Reveal::Secret(secret));
        }
    }

    pub fn tell(&self, secret: &str) {
        let listeners: Vec<_> = {
            let mut heard = lock(&self.0);
            if !heard.secrets.insert(secret.to_owned()) {
                return;
            }
            heard.listeners.retain(|one| one.strong_count() > 0);
            heard.listeners.iter().filter_map(Weak::upgrade).collect()
        };
        for listener in listeners {
            listener.reveal(Reveal::Secret(secret));
        }
    }
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct Ask {
    pub id: u64,
    /// The collection run that is waiting. `null` for a send.
    pub run: Option<i64>,
    /// The conversation of the chat panel whose agent caused this, so it is asked there.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub chat: Option<String>,
    pub about: AskAbout,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AskAbout {
    /// A request sent on behalf, because another needs its response, has a question to fill in.
    Questions {
        request: String,
        questions: Vec<Asked>,
    },
    /// A request waiting for an external store. After `keystore.signIn` or `keystore.answer` it
    /// continues by itself.
    SignIn {
        /// Connection ID.
        store: String,
        store_name: String,
        /// The item needed.
        item: String,
        step: Step,
    },
    /// The waiting request, not sent yet. After `vault.unlock` it continues by itself.
    Unlock {
        /// The item needed.
        name: String,
    },
    Script {
        /// Collection name, or request name when it is in no collection.
        owner: String,
        /// The request is in no collection.
        single: bool,
        /// Name of the collection, folder or request holding the script.
        place: String,
        /// The whole script, for the user to read before deciding.
        source: String,
        phase: ScriptPhase,
        /// The running request.
        request: String,
        action: VaultAction,
        /// The item needed comes first, then others the script mentions.
        names: Vec<String>,
        /// The place was already always allowed, but not with this script.
        changed: bool,
    },
    /// An AI agent wants to do something. Shown in any window, since it may work on a workspace
    /// no window has open.
    Agent {
        #[ts(type = "number")]
        turn: i64,
        /// The name the agent gave itself.
        by: String,
        /// The program that started it.
        program: String,
        workspace: String,
        workspace_name: String,
        /// Offers to allow the same for the rest of the turn.
        for_turn: bool,
        action: AgentAction,
    },
    /// A script wants cookies of a host other than the request's. Fields as in `Script`.
    Cookies {
        owner: String,
        single: bool,
        place: String,
        source: String,
        phase: ScriptPhase,
        request: String,
        host: String,
        changed: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum VaultAction {
    Read,
    Write,
    Remove,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "AskAnswer")]
pub(crate) enum Answer {
    Once,
    Always,
    /// Allow the same for the rest of an agent's turn.
    Turn,
    /// Let an agent connect, to read only.
    ReadOnly,
    Deny,
    /// Answers by question name.
    Filled(HashMap<String, String>),
}

/// Enough to reload the page or reopen a window closed by mistake and still have the question.
const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(crate) struct Asks {
    last: AtomicU64,
    waiting: Mutex<BTreeMap<u64, Waiting>>,
    /// When a workspace was seen without windows. Later questions do not wait again, since one
    /// collection run may ask hundreds of times.
    alone_since: Mutex<BTreeMap<Option<String>, Instant>>,
}

struct Waiting {
    workspace: Option<String>,
    ask: Ask,
    reply: oneshot::Sender<Answer>,
}

impl Asks {
    pub fn unlocked(&self) {
        self.go_on(|about| matches!(about, AskAbout::Unlock { .. }));
    }

    /// This connection just signed in.
    pub fn signed_in(&self, id: &str) {
        self.go_on(|about| matches!(about, AskAbout::SignIn { store, .. } if store == id));
    }

    /// Questions that no longer need asking.
    fn go_on(&self, done: impl Fn(&AskAbout) -> bool) {
        let mut waiting = lock(&self.waiting);
        let ids: Vec<u64> = waiting
            .iter()
            .filter(|(_, one)| done(&one.ask.about))
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some(one) = waiting.remove(&id) {
                let _ = one.reply.send(Answer::Once);
            }
        }
    }

    /// Done when nobody is left to answer.
    async fn abandoned(&self, app: &App, workspace: &Option<String>) {
        loop {
            if app.is_watched(workspace.as_deref()) {
                lock(&self.alone_since).remove(workspace);
            } else {
                let since = *lock(&self.alone_since)
                    .entry(workspace.clone())
                    .or_insert_with(Instant::now);
                if since.elapsed() >= PATIENCE {
                    return;
                }
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    fn answer(&self, id: u64, answer: Answer) {
        // Another window answered first, or the send was canceled.
        if let Some(one) = lock(&self.waiting).remove(&id) {
            let _ = one.reply.send(answer);
        }
    }
}

/// When the send is canceled midway the question must disappear too.
struct Pending<'a> {
    app: &'a App,
    workspace: Option<String>,
    id: u64,
}

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        lock(&self.app.asks().waiting).remove(&self.id);
        let event = AppEvent::AskClosed { id: self.id };
        self.app.emit(self.workspace.take(), event);
    }
}

/// Asks the windows that have this workspace open. With no listener, or after the last window
/// closes, that counts as refusal. A monitor running alone does not ask, even with the app open.
pub(crate) async fn ask(ctx: &Ctx, replies: &Replies, about: AskAbout) -> Answer {
    let app = &ctx.app;
    let mut workspace = ctx.space.as_ref().map(|space| space.id.clone());
    if matches!(about, AskAbout::Agent { .. }) {
        workspace = None;
    }
    if let Some(of) = ctx.monitor.as_ref().filter(|of| of.alone) {
        of.refuse(unanswered(&about));
        return Answer::Deny;
    }
    if !app.is_heard() {
        return Answer::Deny;
    }
    let asks = app.asks();
    let id = asks.last.fetch_add(1, Ordering::Relaxed) + 1;
    let run = replies.run.get().copied();
    let chat = ctx.agent.as_ref().and_then(|seat| {
        let message = seat.session.strip_prefix("chat:")?;
        Some(message.split(':').next()?.to_owned())
    });
    let ask = Ask {
        id,
        run,
        chat,
        about,
    };
    let (reply, answered) = oneshot::channel();
    let waiting = Waiting {
        workspace: workspace.clone(),
        ask: ask.clone(),
        reply,
    };
    lock(&asks.waiting).insert(id, waiting);
    let _pending = Pending {
        app,
        workspace: workspace.clone(),
        id,
    };
    app.emit(workspace.clone(), AppEvent::Asked { ask });
    tokio::select! {
        answer = answered => answer.unwrap_or(Answer::Deny),
        () = asks.abandoned(app, &workspace) => Answer::Deny,
    }
}

/// Why an unattended run is blocked on this question.
fn unanswered(about: &AskAbout) -> String {
    match about {
        AskAbout::Agent { .. } => describe_unanswered(),
        AskAbout::Questions { request, questions } => {
            let names: Vec<&str> = questions.iter().map(|one| one.name.as_str()).collect();
            format!("{request} asks for {} when sending", names.join(", "))
        }
        AskAbout::SignIn {
            store_name, item, ..
        } => keystore::signed_out(store_name, item),
        AskAbout::Unlock { name } => format!("the vault is locked, so \"{name}\" is not available"),
        AskAbout::Script { place, names, .. } => format!(
            "the script of \"{place}\" is not set to Always allow for \"{}\" from the vault",
            names.first().map(String::as_str).unwrap_or_default()
        ),
        AskAbout::Cookies { place, host, .. } => {
            format!(
                "the script of \"{place}\" is not set to Always allow for the cookies of {host}. \
                 Open the app, send that request and choose Always allow"
            )
        }
    }
}

/// Pending questions, for a window just opened or reloaded.
async fn waiting(ctx: Ctx, _: Nothing) -> Result<Vec<Ask>, ApiError> {
    let here = ctx.space.as_ref().map(|space| &space.id);
    let asks = ctx.app.asks();
    // This window just opened: closing it again restarts the wait.
    lock(&asks.alone_since).remove(&here.cloned());
    let waiting = lock(&asks.waiting);
    let mine = waiting
        .values()
        .filter(|one| one.workspace.is_none() || one.workspace.as_ref() == here);
    Ok(mine.map(|one| one.ask.clone()).collect())
}

#[derive(Deserialize, TS)]
struct AnswerAsk {
    id: u64,
    answer: Answer,
}

async fn answer(ctx: Ctx, params: AnswerAsk) -> Result<(), ApiError> {
    ctx.app.asks().answer(params.id, params.answer);
    Ok(())
}

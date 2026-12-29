//! Asking the person before an agent does something.

use std::sync::atomic::Ordering;

use apivo_agent::policy::{Access, Deed, Verdict, decide};
use apivo_store::Kind;
use async_trait::async_trait;
use serde::Serialize;
use ts_rs::TS;

use crate::{
    AppEvent,
    ctx::Ctx,
    domain::asks::{Answer, AskAbout, Replies, ask},
    space::lock,
};

pub(super) const NEEDS_APP: &str =
    "This needs the user's approval. Ask them to open the app, then try again.";
pub(super) const REFUSED: &str =
    "The user did not allow this. Tell them what you wanted to do; do not look for another way.";

/// An agent that can put a question in front of its own user.
#[async_trait]
pub trait AgentClient: Send + Sync {
    /// `for_turn` offers to allow the same for the rest of the turn.
    async fn ask(&self, message: String, for_turn: bool) -> Consent;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Consent {
    Once,
    Turn,
    No,
}

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AgentWhat {
    Created,
    Changed,
    Moved,
    Deleted,
}

/// One item a change touches, before and after, with typed secrets covered.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentChange {
    pub name: String,
    pub kind: Option<Kind>,
    pub what: AgentWhat,
    pub before: String,
    /// For a move, the name of the new place. Empty when it goes back to where it was.
    pub after: String,
}

/// A secret about to go somewhere it never went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentPair {
    /// The variable or vault item, in braces. Empty when the address itself is new.
    pub secret: String,
    pub origin: String,
}

/// Requests that would go to another server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentMove {
    /// Empty when the address could not be worked out before.
    pub from: String,
    pub to: String,
    /// Names of the secrets going along, in braces.
    pub secrets: Vec<String>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentRunLine {
    pub name: String,
    pub method: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentSettingChange {
    pub name: String,
    pub before: String,
    pub after: String,
}

/// What the person is asked to agree to, told in the app's facts and not the agent's words.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AgentAction {
    /// The first time this agent touches the workspace.
    Connect,
    Change {
        changes: Vec<AgentChange>,
    },
    /// An address, authorization, proxy or certificate check changes.
    Sensitive {
        changes: Vec<AgentChange>,
        /// Where requests go now and where they would go.
        moves: Vec<AgentMove>,
    },
    Send {
        request: String,
        method: String,
        url: String,
        environment: Option<String>,
        /// Variables and vault items going with it.
        secrets: Vec<String>,
        new_pairs: Vec<AgentPair>,
    },
    Run {
        /// Requests to be sent, every iteration counted.
        total: u32,
        /// How many use a method that changes data.
        changing: u32,
        iterations: u32,
        requests: Vec<AgentRunLine>,
        new_pairs: Vec<AgentPair>,
    },
    Settings {
        changes: Vec<AgentSettingChange>,
    },
    /// The user types a secret the agent never sees.
    Secret {
        name: String,
        scope: String,
        reason: String,
    },
}

impl AgentAction {
    /// The question as plain text, for a client that draws its own.
    fn text(&self) -> String {
        let names = |changes: &[AgentChange]| {
            let lines: Vec<String> = changes
                .iter()
                .map(|one| format!("{:?} \"{}\"\n{}", one.what, one.name, one.after))
                .collect();
            lines.join("\n")
        };
        match self {
            Self::Connect => "Allow this agent to work on the workspace?".into(),
            Self::Change { changes } => format!("Allow these changes?\n{}", names(changes)),
            Self::Sensitive { changes, moves } => {
                let lines: Vec<String> = moves
                    .iter()
                    .map(|one| {
                        let secrets = one.secrets.join(", ");
                        format!("{} -> {} with {secrets}\n", one.from, one.to)
                    })
                    .collect();
                format!(
                    "Allow this change of address or authorization?\n{}{}",
                    lines.concat(),
                    names(changes)
                )
            }
            Self::Send {
                request,
                method,
                url,
                ..
            } => format!("Send \"{request}\"?\n{method} {url}"),
            Self::Run {
                total,
                changing,
                iterations,
                requests,
                ..
            } => {
                let lines: Vec<String> = requests
                    .iter()
                    .map(|one| format!("{} {}", one.method, one.url))
                    .collect();
                format!(
                    "Send {total} requests in {iterations} iterations, {changing} of them change data?\n{}",
                    lines.join("\n")
                )
            }
            Self::Settings { .. } => "Change app settings?".into(),
            Self::Secret { name, .. } => format!("Type a value for {name}"),
        }
    }
}

pub(crate) fn describe_unanswered() -> String {
    NEEDS_APP.to_owned()
}

/// Asks in the app when a window listens, otherwise through the agent's own client unless the
/// question may only be answered in the app.
pub(super) async fn question(
    ctx: &Ctx,
    action: AgentAction,
    for_turn: bool,
    app_only: bool,
) -> Result<Answer, String> {
    let seat = ctx.agent.as_ref().ok_or_else(|| NEEDS_APP.to_owned())?;
    let workspace = ctx.space().map_err(|error| error.message)?;
    let workspace_name = ctx
        .files(|files| Ok(files.manifest().name.clone()))
        .await
        .map_err(|error| error.message)?;
    let wait = |is_waiting| {
        seat.waiting.store(is_waiting, Ordering::Relaxed);
        ctx.emit(AppEvent::AgentChanged);
    };
    wait(true);
    let answer = if ctx.app.is_heard() {
        let about = AskAbout::Agent {
            turn: seat.turn,
            by: seat.by.name.clone(),
            program: seat.by.program.clone(),
            workspace: workspace.id.clone(),
            workspace_name,
            for_turn,
            action,
        };
        Ok(ask(ctx, &Replies::default(), about).await)
    } else {
        match &seat.client {
            Some(client) if !app_only => Ok(match client.ask(action.text(), for_turn).await {
                Consent::Once => Answer::Once,
                Consent::Turn => Answer::Turn,
                Consent::No => Answer::Deny,
            }),
            _ => Err(NEEDS_APP.to_owned()),
        }
    };
    wait(false);
    answer
}

/// Passes when the permissions allow `deed`, asking first when they say so. `key` names what an
/// "allow for this turn" covers.
pub(super) async fn permit(
    ctx: &Ctx,
    deed: Deed,
    key: &str,
    action: impl FnOnce() -> AgentAction,
) -> Result<(), String> {
    permit_all(ctx, deed, vec![key.to_owned()], action).await
}

/// As [`permit`], for something covered only when every one of `keys` was allowed.
pub(super) async fn permit_all(
    ctx: &Ctx,
    deed: Deed,
    keys: Vec<String>,
    action: impl FnOnce() -> AgentAction,
) -> Result<(), String> {
    let seat = ctx.agent.as_ref().ok_or_else(|| NEEDS_APP.to_owned())?;
    let (for_turn, app_only) = match decide(seat.access, deed) {
        Verdict::Go => return Ok(()),
        Verdict::Never => return Err(never(seat.ceiling.access == Some(Access::Read))),
        Verdict::AskForTurn => (true, false),
        Verdict::AskEveryTime => (false, false),
        Verdict::AskInApp => (false, true),
    };
    let grants: Vec<(i64, String)> = keys.into_iter().map(|key| (seat.turn, key)).collect();
    if for_turn {
        let granted = lock(&ctx.app.agents().granted);
        if grants.iter().all(|one| granted.contains(one)) {
            return Ok(());
        }
    }
    match question(ctx, action(), for_turn, app_only).await? {
        Answer::Once | Answer::Always => Ok(()),
        Answer::Turn => {
            if for_turn {
                lock(&ctx.app.agents().granted).extend(grants);
            }
            Ok(())
        }
        Answer::Deny | Answer::ReadOnly | Answer::Filled(_) => Err(REFUSED.to_owned()),
    }
}

fn never(capped: bool) -> String {
    let why = match capped {
        true => "the workspace file caps agents at read only",
        false => "you are connected read only",
    };
    format!("Not allowed: {why}. The user can change this in Settings > Agents.")
}

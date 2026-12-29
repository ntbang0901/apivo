//! The sync state of a workspace, as the UI reads it.

use std::{
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use apivo_git::Git;
use apivo_local::SyncLink;
use serde::{Deserialize, Serialize};
use tokio::{runtime::Handle, time::sleep};
use ts_rs::TS;

use super::session::{Session, Status, lock};
use crate::{ApiError, App, AppEvent, space::Space};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// The workspace is connected to no server.
    #[default]
    Off,
    Idle,
    Working,
    Offline,
    SignedOut,
    Paused,
    /// Stopped, waiting for the user, see `why`.
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum StopReason {
    /// Many items vanished without the app deleting them.
    Removals,
    /// The workspace is gone from the server, or no longer visible.
    Gone,
    Failed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SyncMode {
    /// Sends after 1.5 quiet seconds, receives when the server says.
    #[default]
    Auto,
    /// Only when the user clicks.
    Manual,
}

/// An item gone from this machine, waiting for the user's answer.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Removal {
    pub id: String,
    /// Tree item type, or `monitor`, `file`.
    pub kind: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct ServerRef {
    pub id: String,
    pub name: String,
    pub address: String,
}

/// The workspace is on another Git branch than at the last sync.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct BranchNote {
    pub current: String,
    pub previous: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LinkState {
    pub mode: SyncMode,
    pub phase: Phase,
    pub why: Option<StopReason>,
    /// A sentence saying why it stopped or is offline.
    pub message: Option<String>,
    /// Changes the server has not received.
    pub pending: u32,
    /// Conflicts waiting for a choice.
    pub questions: u32,
    /// Things waiting: broken files, needing a newer app, not editable, to be reviewed.
    pub held: u32,
    #[ts(type = "number | null")]
    pub synced_at: Option<i64>,
    pub server: Option<ServerRef>,
    /// User name in use on that server.
    pub account: Option<String>,
    pub removals: Vec<Removal>,
    pub branch: Option<BranchNote>,
    /// IDs of items with open conflicts.
    pub asking: Vec<String>,
    /// The workspace is in a Git repository.
    pub git: bool,
}

/// `None` when not connected.
pub(crate) fn of(
    app: &App,
    space: &Space,
    link: Option<SyncLink>,
    status: Status,
) -> Result<LinkState, ApiError> {
    let git = Git::repo_of(&space.root).is_some();
    let Some(link) = link else {
        return Ok(LinkState {
            git,
            ..LinkState::default()
        });
    };
    let row = app
        .db()
        .remotes()?
        .into_iter()
        .find(|row| row.id == link.remote);
    let sessions = app.db().sessions(crate::domain::remote::CLIENT)?;
    let account = sessions.into_iter().find(|one| one.remote == link.remote);
    let phase = if link.paused {
        Phase::Paused
    } else if status.signed_out || account.is_none() {
        Phase::SignedOut
    } else if status.stopped.is_some() {
        Phase::Stopped
    } else if status.offline {
        // Retrying in the background is still offline until the server answers.
        Phase::Offline
    } else if status.working {
        Phase::Working
    } else {
        Phase::Idle
    };
    let branch = match (Git::branch_of(&space.root), link.branch) {
        (Some(current), Some(previous)) if current != previous => {
            Some(BranchNote { current, previous })
        }
        _ => None,
    };
    Ok(LinkState {
        mode: if link.mode == "manual" {
            SyncMode::Manual
        } else {
            SyncMode::Auto
        },
        phase,
        why: status.stopped,
        message: status.message,
        pending: status.pending,
        questions: status.questions,
        held: status.held.saturating_add(
            u32::try_from(status.broken.len() + status.unreviewed.len()).unwrap_or(u32::MAX),
        ),
        synced_at: link.synced_at,
        server: row.map(|row| ServerRef {
            id: row.id,
            name: row.name,
            address: row.address,
        }),
        account: account.map(|one| one.login),
        removals: status.removals,
        branch,
        asking: status.asking,
        git,
    })
}

/// Changes within this window report once, with the state at its end.
const GATHER: Duration = Duration::from_millis(200);

/// About to tell windows. A round finishing within [`GATHER`] does not flash "syncing" in the
/// status bar.
pub(crate) fn publish(app: &App, session: &Arc<Session>) {
    if session.telling.swap(true, Ordering::AcqRel) {
        return;
    }
    let Ok(runtime) = Handle::try_current() else {
        session.telling.store(false, Ordering::Release);
        return tell(app, session);
    };
    let (weak, session) = (app.downgrade(), session.clone());
    runtime.spawn(async move {
        sleep(GATHER).await;
        // Lower the flag before reading: a change after the read must queue a new report.
        session.telling.store(false, Ordering::Release);
        if let Some(app) = weak.upgrade() {
            tell(&app, &session);
        }
    });
}

/// Reports when something differs from last time.
fn tell(app: &App, session: &Session) {
    let Some(space) = app.space(&session.workspace) else {
        return;
    };
    let found = app
        .db()
        .sync_link(&session.workspace)
        .map_err(ApiError::from);
    let Ok(state) = found.and_then(|link| of(app, &space, link, session.status())) else {
        return;
    };
    let mut told = lock(&session.told);
    if told.as_ref() != Some(&state) {
        *told = Some(state.clone());
        app.emit(
            Some(session.workspace.clone()),
            AppEvent::SyncChanged { state },
        );
    }
}

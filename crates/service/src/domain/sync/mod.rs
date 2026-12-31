//! Syncs workspaces with a self-hosted server: connect, run in the background, ask on conflicts.

mod access;
mod asking;
mod connect;
mod disk;
mod questions;
mod removed;
mod round;
mod rows;
mod session;
mod sides;
mod spots;
mod state;
mod view;
mod worker;

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};

use tokio::{runtime::Handle, sync::watch};

pub(crate) use asking::covered_questions;
pub(crate) use state::LinkState;

use session::{Session, lock};

use crate::{
    ApiError, App,
    domain::remote::{BrowserSlot, Clients},
    route::Route,
    space::Space,
};

pub(crate) fn routes() -> Vec<Route> {
    let routes = [
        view::routes(),
        access::routes(),
        connect::routes(),
        asking::routes(),
        questions::routes(),
        removed::routes(),
    ];
    routes.into_iter().flatten().collect()
}

/// Background tasks of the app.
#[derive(Default)]
pub(crate) struct Hub {
    clients: Clients,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    watches: Mutex<HashMap<String, watch::Sender<u64>>>,
    /// Per workspace, IDs of what was purged from the trash since launch.
    purged: Mutex<HashMap<String, HashSet<String>>>,
    /// Two quick Connect clicks: the second must see the workspace connected, not create another on
    /// the server.
    joining: tokio::sync::Mutex<()>,
}

impl Hub {
    pub fn client(&self, app: &App) -> Result<apivo_http::Client, ApiError> {
        self.clients.get(app)
    }

    pub fn browser(&self) -> &BrowserSlot {
        &self.clients.browser
    }

    /// A connected workspace has a sync task running with it. Call it once a window has joined: the
    /// task ends at once for a workspace nobody uses.
    pub fn opened(&self, app: &App, space: &Space) {
        if !space.is_unused() && matches!(app.db().sync_link(&space.id), Ok(Some(_))) {
            self.session(app, &space.id);
        }
    }

    fn session(&self, app: &App, workspace: &str) -> Arc<Session> {
        let mut sessions = lock(&self.sessions);
        if let Some(session) = sessions
            .get(workspace)
            .filter(|session| !session.is_closed())
        {
            return session.clone();
        }
        let session = Arc::new(Session::new(workspace.to_owned()));
        sessions.insert(workspace.to_owned(), session.clone());
        if let Ok(runtime) = Handle::try_current() {
            runtime.spawn(worker::work(app.downgrade(), session.clone()));
        }
        session
    }

    pub fn purged(&self, workspace: &str, ids: Vec<String>) {
        lock(&self.purged)
            .entry(workspace.to_owned())
            .or_default()
            .extend(ids);
    }

    fn was_purged(&self, workspace: &str, id: &str) -> bool {
        lock(&self.purged)
            .get(workspace)
            .is_some_and(|ids| ids.contains(id))
    }

    /// A file in the workspace changed.
    pub fn changed(&self, workspace: &str) {
        if let Some(session) = lock(&self.sessions).get(workspace) {
            session.local.notify_one();
        }
    }

    /// A window closed the workspace: the task stops when it sees nobody uses it.
    pub fn left(&self, workspace: &str) {
        if let Some(session) = lock(&self.sessions).get(workspace) {
            session.wake.notify_one();
        }
    }

    fn drop_session(&self, session: &Arc<Session>) {
        let mut sessions = lock(&self.sessions);
        let is_same = |kept: &Arc<Session>| Arc::ptr_eq(kept, session);
        if sessions.get(&session.workspace).is_some_and(is_same) {
            sessions.remove(&session.workspace);
        }
    }

    fn watch(&self, app: &App, remote: &str) -> watch::Receiver<u64> {
        let mut watches = lock(&self.watches);
        if let Some(news) = watches.get(remote).filter(|news| news.receiver_count() > 0) {
            return news.subscribe();
        }
        let (news, heard) = watch::channel(0);
        watches.insert(remote.to_owned(), news.clone());
        if let Ok(runtime) = Handle::try_current() {
            runtime.spawn(worker::watch(app.downgrade(), remote.to_owned(), news));
        }
        heard
    }

    /// Signed in or out: every workspace of that server retries.
    pub fn server_changed(&self, app: &App, remote: &str) {
        let sessions: Vec<Arc<Session>> = lock(&self.sessions).values().cloned().collect();
        for session in sessions {
            let link = app.db().sync_link(&session.workspace).ok().flatten();
            if link.is_none_or(|link| link.remote != remote) {
                continue;
            }
            session.with_open(apivo_sync::Engine::resume);
            session.set_status(|status| {
                status.signed_out = false;
                status.stopped = None;
                status.message = None;
            });
            session.wake.notify_one();
        }
    }

    /// Disconnects: touches no file.
    pub async fn unlink(&self, app: &App, workspace: &str) -> Result<(), ApiError> {
        let session = lock(&self.sessions).remove(workspace);
        if let Some(session) = session {
            // May have to wait for a file write to finish.
            tokio::task::spawn_blocking(move || session.close()).await?;
        }
        app.db().disconnect_sync(workspace)?;
        app.emit(
            Some(workspace.to_owned()),
            crate::AppEvent::SyncChanged {
                state: LinkState::default(),
            },
        );
        Ok(())
    }
}

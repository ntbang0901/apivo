//! The integrated terminal: the user's real shell in the workspace directory.
//!
//! The window polls for new text rather than listening to events. A command printing faster than
//! drawing then waits, and a reloaded page asks from the start and gets everything.

mod session;

use std::{
    collections::HashMap,
    iter,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use base64::{Engine as _, prelude::BASE64_STANDARD};
use portable_pty::PtySize;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use ts_rs::TS;

use self::session::Session;
use crate::{
    ApiError,
    ctx::Ctx,
    domain::command_line,
    route::{Nothing, Route},
    space::lock,
};

/// Answer empty after this long, so a reloaded page's question is not held forever.
const LONGEST_WAIT: Duration = Duration::from_secs(25);

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("terminal.list", list),
        Route::new("terminal.start", start),
        Route::new("terminal.read", read),
        Route::new("terminal.write", write),
        Route::new("terminal.resize", resize),
        Route::new("terminal.close", close),
    ]
}

/// Which shell the integrated terminal runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shell {
    /// Disallow opening terminals. Whoever can call the app can run any command through one, so
    /// anything exposing the app beyond its window must decide.
    Off,
    /// The user's login shell.
    Login,
    Program(PathBuf),
}

/// Open terminals of every workspace, in opening order.
#[derive(Default)]
pub(crate) struct Terminals {
    sessions: Mutex<Vec<Arc<Session>>>,
    news: watch::Sender<()>,
}

impl Terminals {
    fn of(&self, workspace: &str) -> Vec<Arc<Session>> {
        let mut sessions = lock(&self.sessions).clone();
        sessions.retain(|session| session.workspace == workspace);
        sessions
    }

    fn find(&self, workspace: &str, id: &str) -> Option<Arc<Session>> {
        let sessions = self.of(workspace);
        sessions.into_iter().find(|session| session.id == id)
    }

    /// Names get a number when repeated, and keep it until closed even if an earlier one closes
    /// first.
    fn add(&self, mut session: Session) -> Arc<Session> {
        let mut sessions = lock(&self.sessions);
        let is_taken = |name: &str| {
            let mut others = sessions.iter();
            others.any(|other| other.workspace == session.workspace && other.name == name)
        };
        let numbered = (2..).map(|number| format!("{} {number}", session.name));
        let name = iter::once(session.name.clone())
            .chain(numbered)
            .find(|name| !is_taken(name));
        session.name = name.unwrap_or_default();
        let session = Arc::new(session);
        sessions.push(session.clone());
        drop(sessions);
        self.news.send_replace(());
        session
    }

    fn remove(&self, is_closed: impl Fn(&Session) -> bool) {
        lock(&self.sessions).retain(|session| !is_closed(session));
        self.news.send_replace(());
    }

    pub fn close_workspace(&self, workspace: &str) {
        self.remove(|session| session.workspace == workspace);
    }

    fn after(&self, workspace: &str, seen: &HashMap<String, u64>) -> TerminalNews {
        let sessions = self.of(workspace);
        let is_gone = |id: &&String| !sessions.iter().any(|session| session.id == **id);
        TerminalNews {
            gone: seen.keys().filter(is_gone).cloned().collect(),
            parts: sessions
                .iter()
                .filter_map(|session| {
                    let printed = session.read(seen.get(&session.id).copied())?;
                    Some(TerminalPart {
                        id: session.id.clone(),
                        name: session.name.clone(),
                        data: BASE64_STANDARD.encode(printed.bytes),
                        next: printed.next,
                        lost: printed.lost,
                        exit: printed.exit,
                    })
                })
                .collect(),
        }
    }
}

fn session(ctx: &Ctx, id: &str) -> Result<Arc<Session>, ApiError> {
    ctx.app
        .terminals()
        .find(&ctx.space()?.id, id)
        .ok_or_else(|| ApiError::not_found("this terminal is closed"))
}

#[derive(Serialize, TS)]
struct TerminalInfo {
    id: String,
    /// Shell name, numbered when several are alike.
    name: String,
    /// A command is running, so typing goes to it.
    busy: bool,
}

impl TerminalInfo {
    fn of(session: &Session) -> Self {
        Self {
            id: session.id.clone(),
            name: session.name.clone(),
            busy: session.is_busy(),
        }
    }
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<TerminalInfo>, ApiError> {
    let sessions = ctx.app.terminals().of(&ctx.space()?.id);
    Ok(sessions
        .iter()
        .map(|session| TerminalInfo::of(session))
        .collect())
}

#[derive(Deserialize, TS)]
struct StartTerminal {
    cols: u16,
    rows: u16,
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        cols,
        rows,
        ..PtySize::default()
    }
}

async fn start(ctx: Ctx, params: StartTerminal) -> Result<TerminalInfo, ApiError> {
    let space = ctx.space()?.clone();
    let session = tokio::task::spawn_blocking(move || {
        let terminals = ctx.app.terminals();
        let session = Session::start(
            ctx.app.shell(),
            &space.root,
            space.id.clone(),
            size(params.cols, params.rows),
            terminals.news.clone(),
            command_line::own_tools(&ctx.app),
        )?;
        Ok::<_, ApiError>(terminals.add(session))
    });
    Ok(TerminalInfo::of(&*session.await??))
}

#[derive(Deserialize, TS)]
struct ReadTerminals {
    /// The `next` last received per terminal. Terminals not listed are sent from the start.
    seen: HashMap<String, u64>,
}

#[derive(Default, Serialize, TS)]
struct TerminalNews {
    parts: Vec<TerminalPart>,
    /// Terminals in `seen` that are gone.
    gone: Vec<String>,
}

#[derive(Serialize, TS)]
struct TerminalPart {
    id: String,
    name: String,
    /// Base64, since a part may end inside a multibyte character.
    data: String,
    next: u64,
    /// A piece before was lost; clear the screen before drawing on.
    lost: bool,
    /// Exit code once the shell ended.
    exit: Option<u32>,
}

/// Waits until something is new in the workspace's terminals.
async fn read(ctx: Ctx, params: ReadTerminals) -> Result<TerminalNews, ApiError> {
    let space = ctx.space()?;
    let terminals = ctx.app.terminals();
    let mut news = terminals.news.subscribe();
    let waiting = async {
        loop {
            let found = terminals.after(&space.id, &params.seen);
            let is_empty = found.parts.is_empty() && found.gone.is_empty();
            if !is_empty || news.changed().await.is_err() {
                return found;
            }
        }
    };
    let found = tokio::time::timeout(LONGEST_WAIT, waiting).await;
    Ok(found.unwrap_or_default())
}

#[derive(Deserialize, TS)]
struct WriteTerminal {
    id: String,
    data: String,
}

/// The caller must wait for the previous keystrokes before sending the next, so text is not
/// reordered.
async fn write(ctx: Ctx, params: WriteTerminal) -> Result<(), ApiError> {
    let session = session(&ctx, &params.id)?;
    tokio::task::spawn_blocking(move || session.write(params.data.as_bytes())).await?
}

#[derive(Deserialize, TS)]
struct ResizeTerminal {
    id: String,
    cols: u16,
    rows: u16,
}

async fn resize(ctx: Ctx, params: ResizeTerminal) -> Result<(), ApiError> {
    session(&ctx, &params.id)?.resize(size(params.cols, params.rows))
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct CloseTerminal {
    id: String,
    /// Close even with a command running.
    force: Option<bool>,
}

/// `false` when a command is running and the user must be asked first.
async fn close(ctx: Ctx, params: CloseTerminal) -> Result<bool, ApiError> {
    let terminals = ctx.app.terminals();
    let session = terminals.find(&ctx.space()?.id, &params.id);
    let is_busy = session.is_some_and(|session| session.is_busy());
    if is_busy && params.force != Some(true) {
        return Ok(false);
    }
    terminals.remove(|session| session.id == params.id);
    Ok(true)
}

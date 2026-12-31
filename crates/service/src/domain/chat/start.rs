//! Starting an agent's process and opening its session, with the app as its only tool server.

use std::{
    collections::BTreeMap,
    ffi::OsString,
    path::{Path, PathBuf},
    time::Duration,
};

use apivo_acp::{CallError, Client, Incoming, Launch, McpServer, Session};
use apivo_shared::workspace::folder_in;
use tokio::sync::mpsc;

use super::{
    agents::{self, Known},
    entries::ChatNotice,
};
use crate::App;

/// How an agent finds the conversation it belongs to when it calls into the app.
pub(crate) const SESSION: &str = "APIVO_AGENT_SESSION";
/// What `SESSION` starts with, so a code nobody knows any more is still recognised as one.
pub(crate) const CODE: &str = "chat-";
const DATA: &str = "APIVO_DATA";
/// A first start may load a large program and check for a sign-in.
const PATIENCE: Duration = Duration::from_secs(60);
const PATIENCE_IN_TESTS: Duration = Duration::from_secs(10);

/// Why there is no agent to talk to, in the words the conversation shows.
#[derive(Debug)]
pub(super) struct Problem {
    pub notice: ChatNotice,
    pub detail: Vec<String>,
}

impl Problem {
    pub fn new(notice: ChatNotice, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        let detail = match detail.is_empty() {
            true => vec![],
            false => vec![detail],
        };
        Self { notice, detail }
    }
}

pub(super) struct Wanted<'a> {
    pub known: &'static Known,
    /// The workspace's ID and folder.
    pub workspace: (&'a str, &'a Path),
    /// The code folder, when the user added one.
    pub folder: Option<&'a str>,
    /// The session of an earlier process, to go on with.
    pub session: Option<&'a str>,
}

pub(super) struct Started {
    pub client: Client,
    pub incoming: mpsc::Receiver<Incoming>,
    pub code: String,
    pub session: Session,
    pub resumable: bool,
    /// What it said while the session opened, such as its commands.
    pub early: Vec<Incoming>,
}

fn new_code() -> Result<String, Problem> {
    let mut bytes = [0_u8; 32];
    openssl::rand::rand_bytes(&mut bytes)
        .map_err(|error| Problem::new(ChatNotice::StartFailed, error.to_string()))?;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!("{CODE}{hex}"))
}

/// The user's own environment with the terminal's `PATH`, without anything that steers this app.
fn environment(path: &[PathBuf]) -> BTreeMap<OsString, OsString> {
    let mut env: BTreeMap<OsString, OsString> = std::env::vars_os()
        .filter(|(name, _)| {
            let name = name.to_string_lossy();
            !(name.starts_with("APIVO_") || name.starts_with("S1POST_"))
        })
        .collect();
    let joined = std::env::join_paths(path).unwrap_or_default();
    env.insert("PATH".into(), joined);
    env
}

/// Where an agent works when the user added no code folder: empty, and not the workspace, whose
/// files must only change through the app.
fn own_folder(app: &App, workspace: &str) -> PathBuf {
    folder_in(&app.data_dir().join("agents").join("work"), workspace)
}

pub(super) async fn launch(app: &App, wanted: Wanted<'_>) -> Result<Started, Problem> {
    let path = app.agent_path(false).await;
    let failed = |why: String| Problem::new(ChatNotice::StartFailed, why);
    let command = agents::start(app, wanted.known, &path)
        .await
        .map_err(|error| failed(error.message))?;
    let program = app
        .program()
        .ok_or_else(|| failed("this build has no apivo command".into()))?;
    let cwd = match wanted.folder {
        Some(folder) => PathBuf::from(folder),
        None => {
            let own = own_folder(app, wanted.workspace.0);
            std::fs::create_dir_all(&own).map_err(|error| failed(error.to_string()))?;
            own
        }
    };
    if !cwd.is_dir() {
        return Err(failed(format!("there is no folder {}", cwd.display())));
    }
    let code = new_code()?;
    let mut env = environment(&path);
    env.insert(SESSION.into(), code.clone().into());
    for (name, value) in command.env {
        env.insert(name.into(), value);
    }
    let launch = Launch {
        program: command.program,
        args: command.args,
        env,
        cwd: cwd.clone(),
    };
    let server = McpServer {
        name: "apivo".into(),
        command: program.display().to_string(),
        args: vec![
            "mcp".into(),
            "--workspace".into(),
            wanted.workspace.1.display().to_string(),
        ],
        env: vec![
            (SESSION.into(), code.clone()),
            (DATA.into(), app.data_dir().display().to_string()),
        ],
    };
    let (client, mut incoming) =
        Client::start(&launch).map_err(|error| failed(error.to_string()))?;
    let patience = match app.fake_agent() {
        Some(_) => PATIENCE_IN_TESTS,
        None => PATIENCE,
    };
    let opened = open(
        &client,
        &mut incoming,
        &cwd.display().to_string(),
        &server,
        wanted.session,
        patience,
    )
    .await;
    match opened {
        Ok((session, resumable, early)) => Ok(Started {
            client,
            incoming,
            code,
            session,
            resumable,
            early,
        }),
        Err(mut problem) => {
            if let Some(process) = client.process() {
                // What it wrote on the way out usually says more than the protocol did.
                problem.detail.extend(process.errors());
            }
            client.close();
            std::thread::spawn(move || {
                if let Some(process) = client.process() {
                    process.stop();
                }
            });
            Err(problem)
        }
    }
}

fn problem(error: CallError) -> Problem {
    match error {
        CallError::Refused(error) if error.needs_sign_in() => {
            Problem::new(ChatNotice::SignIn, error.message)
        }
        CallError::Refused(error) => Problem::new(ChatNotice::Refused, error.message),
        CallError::Silent => Problem::new(ChatNotice::Silent, ""),
        CallError::Closed(why) => Problem::new(ChatNotice::from(why), ""),
        CallError::Version(spoken) => Problem::new(ChatNotice::Version, spoken.to_string()),
        CallError::Odd(why) => Problem::new(ChatNotice::NotProtocol, why),
    }
}

async fn open(
    client: &Client,
    incoming: &mut mpsc::Receiver<Incoming>,
    cwd: &str,
    server: &McpServer,
    earlier: Option<&str>,
    patience: Duration,
) -> Result<(Session, bool, Vec<Incoming>), Problem> {
    let version = env!("CARGO_PKG_VERSION");
    let can = client
        .initialize(incoming, version, patience)
        .await
        .map_err(problem)?;
    let resumable = can.load || can.resume;
    let mut early = vec![];
    let session = match earlier {
        None => client
            .new_session(incoming, cwd, server, patience, |heard| early.push(heard))
            .await
            .map_err(problem)?,
        Some(_) if !resumable => return Err(Problem::new(ChatNotice::Gone, "")),
        Some(id) => {
            // The history it replays is already here.
            let replay = can.load;
            client
                .reopen_session(incoming, id, replay, cwd, server, patience, |heard| {
                    if !replay {
                        early.push(heard);
                    }
                })
                .await
                .map_err(|error| match error {
                    // Anything else, such as no network, may pass.
                    CallError::Refused(error) if error.is_unknown_session() => {
                        Problem::new(ChatNotice::Gone, error.message)
                    }
                    other => problem(other),
                })?
        }
    };
    Ok((session, resumable, early))
}

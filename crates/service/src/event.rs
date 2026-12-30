use apivo_local::HistoryEntry;
use apivo_mock::{CallRecord, MockCounts};
use serde::Serialize;
use tokio::sync::broadcast::{Receiver, error::RecvError};
use ts_rs::TS;

use crate::domain::{
    asks::Ask,
    console::ConsoleEntry,
    dataset::DatasetTrouble,
    keystore::KeystoreSignInView,
    login::LoginView,
    monitor::MonitorPoint,
    run::result::{RunCounts, RunEntry, RunRow},
    socket::{SocketClosed, SocketHeartbeat, SocketRetry, SocketState},
    sync::LinkState,
    workspace::CloneStage,
};

/// Told to every window when something changes not caused by that window.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AppEvent {
    /// Items added, edited or deleted, outside edits included.
    ItemsChanged {
        added: Vec<String>,
        changed: Vec<String>,
        removed: Vec<String>,
        /// Order or position in the tree changed.
        moved: bool,
    },
    TrashChanged,
    /// A code mock's `pm.state` changed.
    MockStateChanged {
        id: String,
    },
    /// Workspace monitors were added, edited, deleted, toggled, or another process ran them.
    MonitorsChanged,
    /// A monitor finished a run.
    MonitorRan {
        monitor: String,
        point: MonitorPoint,
    },
    /// A draft was written or dropped. Windows on one workspace share drafts.
    DraftChanged {
        id: String,
        /// The window that wrote it, so it need not hear itself.
        window: Option<String>,
    },
    /// The open workspace's name, description, colour or default environment changed.
    WorkspaceChanged,
    /// The list of workspaces on this machine changed.
    WorkspacesChanged,
    /// The directory moved. Windows must reopen at the new place.
    WorkspaceMoved {
        path: String,
    },
    /// The open workspace's directory is gone.
    WorkspaceLost,
    /// The open workspace was just deleted.
    WorkspaceRemoved,
    /// A send moved to another step before any response.
    Sending {
        send: String,
        /// `host:port` being connected to. `null` once connected and waiting for the server.
        connecting: Option<String>,
    },
    /// A send started or stopped waiting for a value from an external secret store. Several may be
    /// awaited.
    ReadingStore {
        send: String,
        store: String,
        done: bool,
    },
    /// A send's response is arriving and grew. Read it with `response.incoming`.
    Receiving {
        send: String,
        /// Name of the response in memory.
        id: String,
        /// Increases when the server is asked again, such as Digest: drop what was read.
        turn: u32,
        status: u16,
        bytes: u64,
        /// Complete SSE events.
        events: u64,
        /// Fully received; the send only runs post-response scripts now.
        done: bool,
    },
    CloneProgress {
        job: String,
        stage: CloneStage,
        /// Percentage of this phase.
        percent: u8,
    },
    /// Local variable values in these scopes changed, usually by scripts.
    ValuesChanged {
        scopes: Vec<String>,
    },
    CookiesChanged,
    /// A token was fetched, refreshed, chosen or deleted.
    TokensChanged,
    /// A pending sign-in moved to another step.
    LoginChanged {
        login: LoginView,
    },
    /// A followed `.env` file changed, or the followed list did.
    EnvFilesChanged,
    SettingsChanged,
    HistoryAdded {
        entry: HistoryEntry,
    },
    HistoryChanged,
    Console {
        entries: Vec<ConsoleEntry>,
    },
    /// Items, lock, external stores or vault permissions changed.
    VaultChanged,
    /// An external store sign-in moved to another step.
    KeystoreSignIn {
        view: KeystoreSignInView,
    },
    /// A send or run is waiting for the user. Answer with `asks.answer`, or `vault.unlock` when it
    /// waits for the vault.
    Asked {
        ask: Ask,
    },
    /// This question was answered, or the send canceled.
    AskClosed {
        id: u64,
    },
    RunStarted {
        entry: RunEntry,
    },
    /// Requests just finished, batched about every 100 ms.
    RunProgress {
        run: i64,
        rows: Vec<RunRow>,
        counts: RunCounts,
        /// Milliseconds since start.
        elapsed: f64,
        /// The running request, by position in the run's request list.
        now: Option<u32>,
    },
    RunEnded {
        entry: RunEntry,
    },
    /// The list of runs changed: deleted, restored or imported.
    RunsChanged,
    /// A source is loading: `done` of `total` file bytes read.
    DataProgress {
        job: String,
        source: String,
        done: f64,
        total: f64,
    },
    DataReady {
        dataset: String,
        source: String,
    },
    /// The running query got more rows. `done` means finished, even by failure.
    QueryProgress {
        job: String,
        rows: f64,
        done: bool,
        trouble: Option<DatasetTrouble>,
    },
    /// Data files in `datasets/` changed.
    DataFilesChanged,
    /// A session's message log changed. Batched about every 100 ms, without content.
    LiveChanged {
        log: String,
        /// Messages received since the last clear, dropped ones included.
        total: u64,
        /// Sequence number of the latest message, 0 when empty.
        last: u64,
        dropped: u64,
    },
    /// Handling level, ignore list, custom patterns or secret scan results changed.
    ScanChanged,
    /// Scanning for secrets.
    ScanProgress {
        job: String,
        /// Workspaces scanned.
        done: u32,
        total: u32,
        /// ID of the workspace being scanned.
        workspace: String,
    },
    /// A mock started, stopped, switched scenario, or its run history changed.
    MocksChanged,
    /// Whoever remembers a scenario by name, such as run settings not saved yet, has to follow.
    ScenarioRenamed {
        mock: String,
        from: String,
        to: String,
    },
    /// Calls a mock just received, batched about every 100 ms.
    MockCalls {
        #[ts(type = "number")]
        run: i64,
        /// Empty when too many at once: the UI rereads from the log.
        rows: Vec<CallRecord>,
        counts: MockCounts,
    },
    /// A WebSocket session changed state, or the server pinged.
    SocketChanged {
        session: String,
        state: SocketState,
        retry: Option<SocketRetry>,
        closed: Option<SocketClosed>,
        heartbeat: SocketHeartbeat,
        step: u64,
    },
    /// A server was added, removed, signed in or out.
    RemotesChanged,
    /// The open workspace's sync state changed.
    SyncChanged {
        state: LinkState,
    },
    /// An AI agent started or finished something, or its permissions changed.
    AgentChanged,
    /// A conversation in the chat panel got text, a question, or a new state. Read it with
    /// `chat.read`.
    ChatChanged {
        chat: String,
    },
    /// Events were lost because a listener was too slow. The UI must reread everything.
    Resync,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Envelope {
    /// `null` means app-wide.
    pub workspace: Option<String>,
    pub event: AppEvent,
}

/// The event stream to one window.
pub struct Events(pub(crate) Receiver<Envelope>);

impl Events {
    /// The next event, or `None` when the app closed. A too slow listener gets [`AppEvent::Resync`]
    /// instead of the lost ones.
    pub async fn next(&mut self) -> Option<Envelope> {
        match self.0.recv().await {
            Ok(envelope) => Some(envelope),
            Err(RecvError::Lagged(_)) => Some(Envelope {
                workspace: None,
                event: AppEvent::Resync,
            }),
            Err(RecvError::Closed) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::broadcast;

    use super::*;

    #[tokio::test]
    async fn a_listener_that_fell_behind_is_told_to_start_over() {
        let (sender, receiver) = broadcast::channel(2);
        let mut events = Events(receiver);
        for event in [
            AppEvent::TrashChanged,
            AppEvent::CookiesChanged,
            AppEvent::HistoryChanged,
        ] {
            let workspace = Some("w".into());
            sender.send(Envelope { workspace, event }).unwrap();
        }
        drop(sender);
        let mut heard = vec![];
        while let Some(Envelope { workspace, event }) = events.next().await {
            heard.push((workspace, format!("{event:?}")));
        }
        assert_eq!(
            heard,
            [
                (None, "Resync".to_owned()),
                (Some("w".into()), "CookiesChanged".into()),
                (Some("w".into()), "HistoryChanged".into()),
            ]
        );
    }
}

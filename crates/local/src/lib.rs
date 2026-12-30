//! Data that stays on this machine: history, cookies, local variable values, secrets.
//!
//! It all lives in one SQLite file in the app data directory, never inside a workspace directory, so
//! committing a workspace to Git carries nobody's tokens or results.

mod agents;
mod backup_pulls;
mod changes;
mod chats;
mod cookie_grants;
mod cookies;
mod drafts;
mod env_files;
mod grpc;
mod history;
pub mod home;
mod mock_state;
mod mocks;
mod monitor_points;
mod monitors;
mod remotes;
mod runs;
mod scan;
mod seal;
mod secrets;
mod state;
mod syncing;
mod tokens;
mod trash;
mod values;
mod vault;
mod workspaces;

use std::{
    path::Path,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, ErrorCode, OpenFlags, TransactionBehavior};

pub use agents::{
    AGENT_LOG_KEPT, AgentConnection, AgentReach, AgentScript, AgentStep, AgentTurn, script_hash,
};
pub use backup_pulls::BackupPull;
pub use changes::{ChangeKind, ChangeRow, ItemVersion, MERGE_WINDOW};
pub use chats::{Chat, ChatLine};
pub use cookie_grants::CookieGrant;
pub use env_files::EnvFile;
pub use grpc::KeptSchema;
pub use history::{
    HistoryDetail, HistoryEntry, HistoryFilter, HistoryOutcome, HistoryUsage, NewHistory,
    SentAddress, fold,
};
pub use mock_state::MockStateRow;
pub use mocks::{KEPT_CALLS, MockCallFilter, MockCallRow, MockRunRecord, NewMockRun};
pub use monitor_points::{NewPoint, PointFilter, PointRow};
pub use monitors::MonitorRow;
pub use remotes::{RemoteRow, SessionRow};
pub use runs::{INTERRUPTED, NewRun, NewRunItem, RUNNING, RunDetail, RunPart, RunRecord};
pub use scan::{ScanPlaceRow, ScanRunRow, ScanSeen, ScanValueRow};
pub use seal::{FileKey, Key, KeyError, KeySource};
pub use secrets::{SecretInfo, SecretRow};
pub use syncing::{LogRow, SyncLink, SyncRow, SyncRows};
pub use tokens::TokenRow;
pub use trash::TrashEntry;
pub use vault::{
    NewVaultItem, NewVaultStore, StoreSecret, VaultChange, VaultGrant, VaultImported, VaultItem,
    VaultKeyState, VaultLink, VaultStore, check_vault_name, new_recovery_code,
    normal_recovery_code, open_with, seal_with, vault_name,
};
pub use workspaces::{Handover, LocalData, WorkspaceRow};

/// File name inside the app data directory.
pub const DATABASE: &str = "apivo.db";

/// How long to wait while another process is writing.
const BUSY: Duration = Duration::from_secs(5);

/// Each entry raises the data by one version. Only append; never edit a released one.
const MIGRATIONS: [&str; 20] = [
    include_str!("schema/1.sql"),
    include_str!("schema/2.sql"),
    include_str!("schema/3.sql"),
    include_str!("schema/4.sql"),
    include_str!("schema/5.sql"),
    include_str!("schema/6.sql"),
    include_str!("schema/7.sql"),
    include_str!("schema/8.sql"),
    include_str!("schema/9.sql"),
    include_str!("schema/10.sql"),
    include_str!("schema/11.sql"),
    include_str!("schema/12.sql"),
    include_str!("schema/13.sql"),
    include_str!("schema/14.sql"),
    include_str!("schema/15.sql"),
    include_str!("schema/16.sql"),
    include_str!("schema/17.sql"),
    include_str!("schema/18.sql"),
    include_str!("schema/19.sql"),
    include_str!("schema/20.sql"),
];

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("the app database failed: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("stored data is corrupted: {0}")]
    Json(#[from] serde_json::Error),
    #[error("this data was written by a newer version of the app; update the app to open it")]
    Newer,
    #[error("could not decrypt a stored secret")]
    Unsealable,
    #[error("the vault already has an item named \"{0}\"")]
    NameTaken(String),
    #[error("this item is no longer in the vault")]
    NoVaultItem,
    #[error("a store named \"{0}\" already exists")]
    StoreNameTaken(String),
    #[error("the connection to this store was deleted")]
    NoVaultStore,
    #[error("\"{0}\" comes from an external store, so scripts cannot change it")]
    Linked(String),
    #[error(transparent)]
    Key(#[from] KeyError),
}

pub struct Db {
    connection: Mutex<Connection>,
    key_source: Arc<dyn KeySource>,
    key: OnceLock<Key>,
}

impl Db {
    /// The key is in a file named `key` next to the database.
    pub fn open(path: &Path) -> Result<Self, DbError> {
        Self::open_with(path, Arc::new(FileKey(path.with_file_name("key"))))
    }

    pub fn open_with(path: &Path, key: Arc<dyn KeySource>) -> Result<Self, DbError> {
        let db = Self::prepare(Connection::open(path)?, key)?;
        // The app was closed while deletions could still be undone.
        db.purge_history(i64::MAX)?;
        db.purge_runs(i64::MAX)?;
        db.interrupt_runs()?;
        db.purge_mock_runs()?;
        db.interrupt_mock_runs()?;
        db.purge_vault()?;
        db.seal_old_values()?;
        Ok(db)
    }

    /// Opens beside an app that may be running, without purging what can still be undone there.
    pub fn open_beside(path: &Path, key: Arc<dyn KeySource>) -> Result<Self, DbError> {
        Self::prepare(Connection::open(path)?, key)
    }

    /// Read only; never upgrades the data of the installed app.
    pub fn open_read_only(path: &Path, key: Arc<dyn KeySource>) -> Result<Self, DbError> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection = Connection::open_with_flags(path, flags)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        Ok(Self::around(connection, key))
    }

    /// Lost when closed; for tests.
    pub fn in_memory() -> Result<Self, DbError> {
        Self::prepare(Connection::open_in_memory()?, Arc::new(Key::random()?))
    }

    fn prepare(
        mut connection: Connection,
        key_source: Arc<dyn KeySource>,
    ) -> Result<Self, DbError> {
        // Must come first, because a neighbouring process may be creating tables.
        connection.busy_timeout(BUSY)?;
        use_wal(&connection)?;
        connection.pragma_update(None, "synchronous", "normal")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        // Deleted history and cookies can hold tokens, so they must not linger in the file.
        connection.pragma_update(None, "secure_delete", true)?;
        // The app and several commands may write at once. A transaction that reads then writes gets
        // "busy" immediately, while one that takes the write lock up front waits its turn.
        connection.set_transaction_behavior(TransactionBehavior::Immediate);
        if !missing(&connection)?.is_empty() {
            let change = connection.transaction()?;
            // Another program may have finished upgrading while we waited.
            let steps = missing(&change)?;
            for step in steps {
                change.execute_batch(step)?;
            }
            if !steps.is_empty() {
                history::fold_old_rows(&change)?;
            }
            change.pragma_update(None, "user_version", MIGRATIONS.len() as u32)?;
            change.commit()?;
        }
        Ok(Self::around(connection, key_source))
    }

    fn around(connection: Connection, key_source: Arc<dyn KeySource>) -> Self {
        Self {
            connection: Mutex::new(connection),
            key_source,
            key: OnceLock::new(),
        }
    }

    /// The key is requested only when needed, since the OS may show a permission prompt.
    pub fn key(&self) -> Result<&Key, DbError> {
        if let Some(key) = self.key.get() {
            return Ok(key);
        }
        let key = self.key_source.key()?;
        Ok(self.key.get_or_init(|| key))
    }

    /// Copies the write-ahead log into the main file and empties it, since it still holds old rows.
    fn flush(&self) -> Result<(), DbError> {
        // Returns a row saying whether it was busy. If so, the next call finishes.
        self.lock()
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// WAL so a window reading history does not block a send being written. The first switch of a file to
/// WAL reports "busy" immediately instead of waiting, despite the busy timeout.
fn use_wal(connection: &Connection) -> Result<(), DbError> {
    let started = Instant::now();
    loop {
        match connection.pragma_update(None, "journal_mode", "wal") {
            Err(error)
                if error.sqlite_error_code() == Some(ErrorCode::DatabaseBusy)
                    && started.elapsed() < BUSY =>
            {
                thread::sleep(Duration::from_millis(10));
            }
            done => return Ok(done?),
        }
    }
}

/// Upgrade steps this file has not been through.
fn missing(connection: &Connection) -> Result<&'static [&'static str], DbError> {
    let version: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    MIGRATIONS.get(version as usize..).ok_or(DbError::Newer)
}

/// Unix milliseconds, the time unit of every table.
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis().try_into().unwrap_or(i64::MAX))
}

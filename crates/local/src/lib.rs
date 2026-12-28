//! Dữ liệu chỉ thuộc về máy này: lịch sử, cookie, giá trị riêng của biến, giá trị bí mật.
//!
//! Tất cả nằm trong một file SQLite ở thư mục dữ liệu của app, không bao giờ nằm trong thư mục
//! workspace. Nhờ vậy commit workspace lên Git không kéo theo token hay kết quả của ai.

mod changes;
mod cookie_grants;
mod cookies;
mod drafts;
mod env_files;
mod grpc;
mod history;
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

pub use changes::{ChangeKind, ChangeRow, ItemVersion, MERGE_WINDOW};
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
    VaultKeyState, VaultLink, VaultStore, check_vault_name, new_recovery_code, open_with,
    seal_with, vault_name,
};
pub use workspaces::{Handover, LocalData, WorkspaceRow};

/// Tên file trong thư mục dữ liệu của app.
pub const DATABASE: &str = "s1post.db";

/// Đợi chừng này khi tiến trình khác đang ghi.
const BUSY: Duration = Duration::from_secs(5);

/// Mỗi phần tử đưa dữ liệu lên thêm một phiên bản. Chỉ thêm vào cuối, không sửa cái đã phát hành.
const MIGRATIONS: [&str; 17] = [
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
];

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("cơ sở dữ liệu của app báo lỗi: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("dữ liệu đã lưu bị hỏng: {0}")]
    Json(#[from] serde_json::Error),
    #[error("dữ liệu do bản app mới hơn tạo ra; hãy cập nhật app")]
    Newer,
    #[error("không giải mã được giá trị bí mật đã lưu")]
    Unsealable,
    #[error("két đã có mục tên \"{0}\"")]
    NameTaken(String),
    #[error("mục này không còn trong két")]
    NoVaultItem,
    #[error("đã có kho tên \"{0}\"")]
    StoreNameTaken(String),
    #[error("kết nối tới kho này đã bị xóa")]
    NoVaultStore,
    #[error("mục \"{0}\" lấy từ kho ngoài nên script không sửa được")]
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
    /// Khóa nằm trong file cạnh cơ sở dữ liệu, tên là `key`.
    pub fn open(path: &Path) -> Result<Self, DbError> {
        Self::open_with(path, Arc::new(FileKey(path.with_file_name("key"))))
    }

    pub fn open_with(path: &Path, key: Arc<dyn KeySource>) -> Result<Self, DbError> {
        let db = Self::prepare(Connection::open(path)?, key)?;
        // Lần trước app đã tắt trong lúc còn hoàn tác được.
        db.purge_history(i64::MAX)?;
        db.purge_runs(i64::MAX)?;
        db.interrupt_runs()?;
        db.purge_mock_runs()?;
        db.interrupt_mock_runs()?;
        db.purge_vault()?;
        db.seal_old_values()?;
        Ok(db)
    }

    /// Mở cạnh một app có thể đang chạy: không xóa hẳn những gì người dùng còn hoàn tác được ở đó.
    pub fn open_beside(path: &Path, key: Arc<dyn KeySource>) -> Result<Self, DbError> {
        Self::prepare(Connection::open(path)?, key)
    }

    /// Chỉ đọc, không nâng phiên bản dữ liệu của app đang cài.
    pub fn open_read_only(path: &Path, key: Arc<dyn KeySource>) -> Result<Self, DbError> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection = Connection::open_with_flags(path, flags)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        Ok(Self::around(connection, key))
    }

    /// Mất khi đóng app, dùng cho test.
    pub fn in_memory() -> Result<Self, DbError> {
        Self::prepare(Connection::open_in_memory()?, Arc::new(Key::random()?))
    }

    fn prepare(
        mut connection: Connection,
        key_source: Arc<dyn KeySource>,
    ) -> Result<Self, DbError> {
        // Phải đặt trước mọi lệnh khác, vì tiến trình bên cạnh có thể đang dựng bảng.
        connection.busy_timeout(BUSY)?;
        use_wal(&connection)?;
        connection.pragma_update(None, "synchronous", "normal")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        // Lịch sử và cookie đã xóa có thể chứa token, nên không được nằm lại trong file.
        connection.pragma_update(None, "secure_delete", true)?;
        // App và nhiều lệnh có thể cùng ghi. Giao dịch đọc trước rồi mới ghi thì bị báo bận ngay, còn
        // giành quyền ghi từ đầu thì được đợi tới lượt.
        connection.set_transaction_behavior(TransactionBehavior::Immediate);
        if !missing(&connection)?.is_empty() {
            let change = connection.transaction()?;
            // Trong lúc đợi, chương trình khác có thể đã nâng cấp xong.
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

    /// Khóa chỉ được hỏi khi thật sự cần, vì hệ điều hành có thể hiện hộp thoại xin phép.
    pub fn key(&self) -> Result<&Key, DbError> {
        if let Some(key) = self.key.get() {
            return Ok(key);
        }
        let key = self.key_source.key()?;
        Ok(self.key.get_or_init(|| key))
    }

    /// Chép nhật ký ghi vào file chính rồi làm rỗng nó, vì bản cũ của dòng vừa đổi còn nằm trong đó.
    fn flush(&self) -> Result<(), DbError> {
        // Trả về một dòng báo có bận hay không. Bận thì lần sau làm tiếp.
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

/// WAL để cửa sổ đang đọc lịch sử không chặn lần gửi đang ghi. Riêng lần đổi sang WAL đầu tiên của một
/// file thì SQLite báo bận ngay chứ không đợi, dù đã đặt thời gian đợi.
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

/// Những bước nâng cấp file này chưa đi qua.
fn missing(connection: &Connection) -> Result<&'static [&'static str], DbError> {
    let version: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    MIGRATIONS.get(version as usize..).ok_or(DbError::Newer)
}

/// Mili giây từ 1970, đơn vị thời gian của mọi bảng.
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis().try_into().unwrap_or(i64::MAX))
}

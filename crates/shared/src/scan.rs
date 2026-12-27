//! Nhận ra mật khẩu, token và khóa viết thẳng trong phần tử của workspace, theo đúng mức xử lý và
//! danh sách bỏ qua mà người dùng đã đặt trong app.

mod code;
mod judge;
mod spots;

use std::{fs, io, path::Path};

use s1post_core::value_to_text;
use s1post_git::Git;
use s1post_local::{Db, DbError, Key, ScanValueRow, VaultItem};
use s1post_runner::Redactor;
use s1post_scan::{CustomPattern, IGNORE_FILE, Ignores, PATTERNS_KEY, Scanner, new_salt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

pub use code::{MockCode, mock_codes};
pub use judge::{Judge, Mark};
pub use spots::{Spot, spots, spots_in_comments, spots_in_headers, spots_in_text, units};

use crate::{
    Error,
    values::{Layer, Values},
};

pub const MODE_KEY: &str = "scanMode";
/// Muối của máy này, để mã băm trong kết quả quét không đối chiếu được giữa hai máy.
const SALT_KEY: &str = "scanSalt";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ScanMode {
    /// Chỉ nhắc, và chỉ khi workspace nằm trong Git.
    #[default]
    Auto,
    /// Chỉ nhắc, ở mọi lần lưu.
    Warn,
    /// Chưa xử lý thì không ghi vào file.
    Block,
    Off,
}

impl ScanMode {
    pub fn read(db: &Db, workspace: &str) -> Result<Self, DbError> {
        let saved = db.state(workspace, MODE_KEY)?;
        Ok(saved
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default())
    }

    /// Có xét mỗi khi lưu không.
    pub fn is_active(self, root: &Path) -> bool {
        match self {
            Self::Auto => Git::repo_of(root).is_some(),
            Self::Warn | Self::Block => true,
            Self::Off => false,
        }
    }
}

/// Người dùng đã làm gì với một giá trị.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ScanStatus {
    New,
    /// Đã cất vào biến bí mật hoặc két.
    Stored,
    /// Đã thu hồi khóa ở nơi cấp.
    Revoked,
    /// Không phải bí mật.
    Ignored,
    /// Biết và chấp nhận để vậy.
    Accepted,
}

impl ScanStatus {
    pub fn saved(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Ignored => "ignored",
            Self::Stored => "stored",
            Self::Revoked => "revoked",
            Self::Accepted => "accepted",
        }
    }

    pub fn of(row: &ScanValueRow) -> Self {
        // Còn nằm trong file thì danh sách bỏ qua của workspace quyết định. Giá trị chỉ còn trong lịch
        // sử Git thì không workspace nào nhớ hộ.
        if row.ignored == row.places && (row.places > 0 || row.status == "ignored") {
            return Self::Ignored;
        }
        match row.status.as_str() {
            "stored" => Self::Stored,
            "revoked" => Self::Revoked,
            "accepted" => Self::Accepted,
            _ => Self::New,
        }
    }
}

/// Danh sách bỏ qua của workspace. Chưa có file thì là danh sách trống với muối mới.
pub fn read_ignores(root: &Path) -> Result<Ignores, Error> {
    match fs::read_to_string(root.join(IGNORE_FILE)) {
        Ok(text) => Ignores::parse(&text)
            .map_err(|why| Error::refused(format!("{why}. Sửa hoặc xóa file rồi làm lại"))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Ignores::new()),
        Err(error) => Err(Error::refused(format!(
            "không đọc được file {IGNORE_FILE}: {error}"
        ))),
    }
}

pub fn salt(db: &Db) -> Result<String, DbError> {
    if let Some(Value::String(salt)) = db.state("", SALT_KEY)? {
        return Ok(salt);
    }
    let salt = new_salt();
    db.set_state("", SALT_KEY, Some(&Value::from(salt.clone())))?;
    Ok(salt)
}

/// Mẫu người dùng tự viết trên máy này. Danh sách do bản khác ghi mà bản này không đọc được thì coi
/// như trống.
pub fn custom_patterns(db: &Db) -> Result<Vec<CustomPattern>, DbError> {
    let saved = db.state("", PATTERNS_KEY)?;
    Ok(saved
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default())
}

/// Bộ tìm dùng cùng danh sách tên nhạy cảm với bộ che.
pub fn scanner(known: Vec<String>, patterns: &[CustomPattern]) -> Scanner {
    let names = Redactor::new();
    let scanner = Scanner::new(move |name| names.field(name, "?") != "?");
    scanner.known(known).custom(patterns)
}

/// Giá trị của mọi biến bí mật trong những layer này.
pub fn secret_values(values: Values<'_>, layers: &[Layer]) -> Result<Vec<String>, DbError> {
    let mut known = vec![];
    for layer in layers {
        let secrets = values.merge(layer)?.scope.values.into_iter();
        let secrets = secrets.filter(|variable| variable.kind.as_deref() == Some("secret"));
        known.extend(secrets.map(|variable| value_to_text(&variable.value)));
    }
    Ok(known)
}

/// Mục lấy từ kho ngoài không có giá trị nào trên máy để so.
fn is_kept_here(item: &VaultItem) -> bool {
    item.has_value && item.link.is_none()
}

/// Két có mục nào giữ giá trị không. Hỏi trước khi lấy khóa két, vì lấy khóa có thể làm hệ điều hành
/// hiện hộp thoại xin phép.
pub fn has_vault_values(db: &Db) -> Result<bool, DbError> {
    Ok(db.vault_items()?.iter().any(is_kept_here))
}

pub fn vault_values(db: &Db, key: &Key) -> Result<Vec<String>, DbError> {
    let mut known = vec![];
    for item in db.vault_items()?.iter().filter(|item| is_kept_here(item)) {
        known.extend(db.vault_value(key, &item.id)?);
    }
    Ok(known)
}

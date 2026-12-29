//! Recognizes passwords, tokens and keys typed directly into workspace items, following the
//! handling level and dismiss list the user set in the app.

mod code;
mod judge;
mod spots;

use std::{fs, io, path::Path};

use apivo_core::value_to_text;
use apivo_git::Git;
use apivo_local::{Db, DbError, Key, ScanValueRow, VaultItem};
use apivo_runner::Redactor;
use apivo_scan::{CustomPattern, IGNORE_FILE, Ignores, PATTERNS_KEY, Scanner, new_salt};
use apivo_store::{EARLIER_SHARED_FILE, SHARED_FILE, shared_file_in};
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
/// This machine's salt, so hashes in scan results cannot be matched between two machines.
const SALT_KEY: &str = "scanSalt";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ScanMode {
    /// Only remind, and only when the workspace is in Git.
    #[default]
    Auto,
    /// Only remind, on every save.
    Warn,
    /// Do not write to file until it is dealt with.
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

    /// Whether to check on every save.
    pub fn is_active(self, root: &Path) -> bool {
        match self {
            Self::Auto => Git::repo_of(root).is_some(),
            Self::Warn | Self::Block => true,
            Self::Off => false,
        }
    }
}

/// What the user did about a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ScanStatus {
    New,
    /// Moved into a secret variable or the vault.
    Stored,
    /// The key was revoked where it was issued.
    Revoked,
    /// Not a secret.
    Ignored,
    /// Known, and accepted as is.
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
        // While it is still in a file, the workspace's dismiss list decides. No workspace remembers
        // a value that only lives on in Git history.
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

/// The workspace's dismiss list. Without the file it is an empty list with a new salt.
///
/// The list under the other name counts too: a teammate may have renamed the workspace file, or not
/// yet, before the two folders were synced or merged.
pub fn read_ignores(root: &Path) -> Result<Ignores, Error> {
    let own = read_list(root, shared_file_in(root))?;
    let other = read_list(root, other_shared_file_in(root));
    match own {
        Some(mut own) => {
            if let Ok(Some(other)) = other {
                own.take_in(other);
            }
            Ok(own)
        }
        None => Ok(other?.unwrap_or_default()),
    }
}

/// Drops the list under the other name once `kept`, which holds all of it, has been written.
pub fn drop_other_list(root: &Path, kept: &Ignores) -> io::Result<()> {
    let name = other_shared_file_in(root);
    match read_list(root, name) {
        Ok(Some(other)) if other.salt == kept.salt => fs::remove_file(root.join(name)),
        _ => Ok(()),
    }
}

fn other_shared_file_in(root: &Path) -> &'static str {
    if shared_file_in(root) == SHARED_FILE {
        EARLIER_SHARED_FILE
    } else {
        SHARED_FILE
    }
}

fn read_list(root: &Path, name: &str) -> Result<Option<Ignores>, Error> {
    match fs::read_to_string(root.join(name)) {
        Ok(text) => Ignores::parse(&text).map(Some).map_err(|why| {
            // The message names the current file name, which may not be this one.
            let why = why.replacen(IGNORE_FILE, name, 1);
            Error::refused(format!("{why}. Fix or delete the file, then retry"))
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::refused(format!(
            "could not read the file {name}: {error}"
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

/// Patterns the user wrote on this machine. A list written by another version that this one cannot
/// read counts as empty.
pub fn custom_patterns(db: &Db) -> Result<Vec<CustomPattern>, DbError> {
    let saved = db.state("", PATTERNS_KEY)?;
    Ok(saved
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default())
}

/// The finder uses the same list of sensitive names as the redactor.
pub fn scanner(known: Vec<String>, patterns: &[CustomPattern]) -> Scanner {
    let names = Redactor::new();
    let scanner = Scanner::new(move |name| names.field(name, "?") != "?");
    scanner.known(known).custom(patterns)
}

/// Values of every secret variable in these layers.
pub fn secret_values(values: Values<'_>, layers: &[Layer]) -> Result<Vec<String>, DbError> {
    let mut known = vec![];
    for layer in layers {
        let secrets = values.merge(layer)?.scope.values.into_iter();
        let secrets = secrets.filter(|variable| variable.kind.as_deref() == Some("secret"));
        known.extend(secrets.map(|variable| value_to_text(&variable.value)));
    }
    Ok(known)
}

/// Items taken from external stores have no value on this machine to compare with.
fn is_kept_here(item: &VaultItem) -> bool {
    item.has_value && item.link.is_none()
}

/// Whether any vault item holds a value. Asked before fetching the vault key, because fetching it
/// may make the operating system show a permission prompt.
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

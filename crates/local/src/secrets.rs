use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Db, DbError, Key, now};

/// Details that go with a secret value, in plain text since they are not secret.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SecretInfo {
    pub note: String,
    /// Only sent to these addresses. Empty means anywhere.
    pub domains: Vec<String>,
}

/// One secret in a list, without its value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SecretRow {
    pub name: String,
    pub info: SecretInfo,
    pub updated_at: i64,
}

impl Db {
    pub fn put_secret(
        &self,
        key: &Key,
        owner: &str,
        name: &str,
        value: &str,
        info: &SecretInfo,
    ) -> Result<(), DbError> {
        let sealed = key.seal(&place(owner, name), value)?;
        self.lock().execute(
            "INSERT INTO secret (owner, name, sealed, info, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (owner, name) DO UPDATE SET sealed = ?3, info = ?4, updated_at = ?5",
            params![owner, name, sealed, serde_json::to_string(info)?, now()],
        )?;
        Ok(())
    }

    pub fn secret(&self, key: &Key, owner: &str, name: &str) -> Result<Option<String>, DbError> {
        let sealed: Option<Vec<u8>> = self
            .lock()
            .prepare_cached("SELECT sealed FROM secret WHERE owner = ?1 AND name = ?2")?
            .query_row([owner, name], |row| row.get(0))
            .optional()?;
        sealed
            .map(|sealed| key.open(&place(owner, name), &sealed))
            .transpose()
    }

    /// Whether there is a value, answerable without the key.
    pub fn has_secret(&self, owner: &str, name: &str) -> Result<bool, DbError> {
        Ok(self
            .lock()
            .prepare_cached("SELECT 1 FROM secret WHERE owner = ?1 AND name = ?2")?
            .exists([owner, name])?)
    }

    /// In name order.
    pub fn secrets(&self, owner: &str) -> Result<Vec<SecretRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT name, info, updated_at FROM secret WHERE owner = ?1 ORDER BY name",
        )?;
        let rows = query.query_map([owner], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;
        rows.map(|row| {
            let (name, info, updated_at) = row?;
            Ok(SecretRow {
                name,
                info: serde_json::from_str(&info)?,
                updated_at,
            })
        })
        .collect()
    }

    pub fn remove_secret(&self, owner: &str, name: &str) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM secret WHERE owner = ?1 AND name = ?2",
            [owner, name],
        )?;
        Ok(())
    }

    /// Every value copied from the vault for monitors, as owner and name pairs.
    pub fn monitor_copies(&self) -> Result<Vec<(String, String)>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            // '0' sorts right after '/', so this is every owner starting with "monitor/".
            "SELECT owner, name FROM secret WHERE owner >= 'monitor/' AND owner < 'monitor0'",
        )?;
        let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Removes every secret of one owner.
    pub fn remove_secrets(&self, owner: &str) -> Result<(), DbError> {
        self.lock()
            .execute("DELETE FROM secret WHERE owner = ?1", [owner])?;
        Ok(())
    }
}

pub(crate) fn place(owner: &str, name: &str) -> String {
    format!("{owner}\n{name}")
}

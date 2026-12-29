//! Connections to external secret stores. Settings are plain text; sign-in keys and sessions are
//! encrypted with the vault key, so locking the vault locks external stores too.

use rusqlite::{OptionalExtension, Row, params};

use super::items::{random_id, taken_store};
use crate::{Db, DbError, Key, now};

/// One connection, without any secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultStore {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// JSON set by the caller.
    pub config: String,
    pub has_credentials: bool,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Default)]
pub struct NewVaultStore {
    pub name: String,
    pub kind: String,
    pub config: String,
}

/// The encrypted columns of a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreSecret {
    Credentials,
    Session,
}

impl StoreSecret {
    fn column(self) -> &'static str {
        match self {
            Self::Credentials => "sealed",
            Self::Session => "session",
        }
    }
}

const COLUMNS: &str = "id, name, kind, config, sealed IS NOT NULL, updated_at";

fn read(row: &Row<'_>) -> rusqlite::Result<VaultStore> {
    Ok(VaultStore {
        id: row.get(0)?,
        name: row.get(1)?,
        kind: row.get(2)?,
        config: row.get(3)?,
        has_credentials: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

impl Db {
    /// In name order.
    pub fn vault_stores(&self) -> Result<Vec<VaultStore>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM vault_store WHERE removed_at IS NULL ORDER BY name"
        ))?;
        let rows = query.query_map([], read)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// `None` when the connection was deleted.
    pub fn vault_store(&self, id: &str) -> Result<Option<VaultStore>, DbError> {
        Ok(self
            .lock()
            .prepare_cached(&format!(
                "SELECT {COLUMNS} FROM vault_store WHERE id = ?1 AND removed_at IS NULL"
            ))?
            .query_row([id], read)
            .optional()?)
    }

    /// Returns the ID of the new connection.
    pub fn add_vault_store(&self, new: &NewVaultStore) -> Result<String, DbError> {
        let id = random_id()?;
        self.lock()
            .execute(
                "INSERT INTO vault_store (id, name, kind, config, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, new.name, new.kind, new.config, now()],
            )
            .map_err(|error| taken_store(error, &new.name))?;
        Ok(id)
    }

    /// Settings and sign-in key go in one write: a key kept for the old address must never be left
    /// next to a new one. `name: None` keeps the name, `credentials: None` removes the key.
    pub fn change_vault_store(
        &self,
        key: &Key,
        id: &str,
        name: Option<&str>,
        config: &str,
        credentials: Option<&str>,
    ) -> Result<(), DbError> {
        let sealed = credentials
            .map(|value| key.seal(&place(id, StoreSecret::Credentials), value))
            .transpose()?;
        let found = self
            .lock()
            .execute(
                "UPDATE vault_store SET name = coalesce(?2, name), config = ?3, sealed = ?4,
                        updated_at = ?5
                 WHERE id = ?1 AND removed_at IS NULL",
                params![id, name, config, sealed, now()],
            )
            .map_err(|error| taken_store(error, name.unwrap_or_default()))?;
        exists(found)
    }

    /// `None` removes it.
    pub fn set_store_secret(
        &self,
        key: &Key,
        id: &str,
        which: StoreSecret,
        value: Option<&str>,
    ) -> Result<(), DbError> {
        let sealed = value
            .map(|value| key.seal(&place(id, which), value))
            .transpose()?;
        let column = which.column();
        let found = self.lock().execute(
            &format!("UPDATE vault_store SET {column} = ?2 WHERE id = ?1 AND removed_at IS NULL"),
            params![id, sealed],
        )?;
        exists(found)
    }

    pub fn store_secret(
        &self,
        key: &Key,
        id: &str,
        which: StoreSecret,
    ) -> Result<Option<String>, DbError> {
        let column = which.column();
        let sealed: Option<Option<Vec<u8>>> = self
            .lock()
            .query_row(
                &format!("SELECT {column} FROM vault_store WHERE id = ?1 AND removed_at IS NULL"),
                [id],
                |row| row.get(0),
            )
            .optional()?;
        sealed
            .ok_or(DbError::NoVaultStore)?
            .map(|sealed| key.open(&place(id, which), &sealed))
            .transpose()
    }

    /// Recoverable with `restore_vault_store` until the next launch.
    pub fn remove_vault_store(&self, id: &str) -> Result<(), DbError> {
        let found = self.lock().execute(
            "UPDATE vault_store SET removed_at = ?2 WHERE id = ?1 AND removed_at IS NULL",
            params![id, now()],
        )?;
        exists(found)
    }

    pub fn restore_vault_store(&self, id: &str) -> Result<(), DbError> {
        let connection = self.lock();
        let name: Option<String> = connection
            .query_row("SELECT name FROM vault_store WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?;
        let found = connection
            .execute(
                "UPDATE vault_store SET removed_at = NULL WHERE id = ?1",
                [id],
            )
            .map_err(|error| taken_store(error, name.as_deref().unwrap_or_default()))?;
        exists(found)
    }
}

fn exists(changed: usize) -> Result<(), DbError> {
    if changed == 0 {
        return Err(DbError::NoVaultStore);
    }
    Ok(())
}

fn place(id: &str, which: StoreSecret) -> String {
    format!("vault store\n{id}\n{}", which.column())
}

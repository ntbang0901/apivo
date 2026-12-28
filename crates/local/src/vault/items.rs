use std::hash::{DefaultHasher, Hash, Hasher};

use openssl::rand::rand_bytes;
use rusqlite::{Connection, ErrorCode, OptionalExtension, Row, params};

use crate::{Db, DbError, Key, now};

/// One vault item, without its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultItem {
    pub id: String,
    pub name: String,
    pub note: String,
    /// Only sent to these hosts. Empty means anywhere.
    pub domains: Vec<String>,
    pub enabled: bool,
    /// Has a value stored here, or points into an external store.
    pub has_value: bool,
    /// Empty when the item holds its own value.
    pub link: Option<VaultLink>,
    pub used_at: Option<i64>,
    pub updated_at: i64,
}

/// Where to get the value in an external store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultLink {
    /// Connection ID. The connection may have been deleted.
    pub store: String,
    pub place: String,
}

#[derive(Clone, Debug, Default)]
pub struct NewVaultItem {
    pub name: String,
    pub value: Option<String>,
    pub note: String,
    pub domains: Vec<String>,
    pub enabled: bool,
    /// When set, `value` is ignored.
    pub link: Option<VaultLink>,
}

/// A `None` field is left unchanged.
#[derive(Clone, Debug, Default)]
pub struct VaultChange {
    pub name: Option<String>,
    pub note: Option<String>,
    pub domains: Option<Vec<String>>,
    pub enabled: Option<bool>,
}

/// The counts of one bulk write into the vault.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VaultImported {
    pub added: usize,
    pub replaced: usize,
    pub kept: usize,
}

const COLUMNS: &str = "id, name, note, domains, enabled, \
     sealed IS NOT NULL OR store IS NOT NULL, used_at, updated_at, store, place";

fn read(row: &Row<'_>) -> rusqlite::Result<VaultItem> {
    let domains: String = row.get(3)?;
    Ok(VaultItem {
        id: row.get(0)?,
        name: row.get(1)?,
        note: row.get(2)?,
        // Treating a damaged list as empty would send the value anywhere.
        domains: serde_json::from_str(&domains).unwrap_or_else(|_| vec!["unknown.invalid".into()]),
        enabled: row.get(4)?,
        has_value: row.get(5)?,
        used_at: row.get(6)?,
        updated_at: row.get(7)?,
        link: match (row.get(8)?, row.get(9)?) {
            (Some(store), Some(place)) => Some(VaultLink { store, place }),
            _ => None,
        },
    })
}

impl Db {
    /// In name order.
    pub fn vault_items(&self) -> Result<Vec<VaultItem>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM vault_item WHERE removed_at IS NULL ORDER BY name"
        ))?;
        let rows = query.query_map([], read)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn vault_item(&self, name: &str) -> Result<Option<VaultItem>, DbError> {
        Ok(self
            .lock()
            .prepare_cached(&format!(
                "SELECT {COLUMNS} FROM vault_item WHERE name = ?1 AND removed_at IS NULL"
            ))?
            .query_row([name], read)
            .optional()?)
    }

    /// Returns the ID of the new item.
    pub fn add_vault_item(&self, key: &Key, new: &NewVaultItem) -> Result<String, DbError> {
        let id = random_id()?;
        let sealed = match new.link {
            Some(_) => None,
            None => seal(key, &id, new.value.as_deref())?,
        };
        insert(&self.lock(), &id, sealed, new)?;
        Ok(id)
    }

    /// Adds a batch of items from an external store, all or nothing.
    pub fn add_vault_links(&self, new: &[NewVaultItem]) -> Result<Vec<String>, DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        let mut ids = vec![];
        for item in new {
            let id = random_id()?;
            insert(&change, &id, None, item)?;
            ids.push(id);
        }
        change.commit()?;
        Ok(ids)
    }

    /// Puts a batch of items with their values into the vault: all of them or none. An existing name is
    /// replaced when `replace`, and kept otherwise.
    pub fn import_vault_items(
        &self,
        key: &Key,
        items: &[NewVaultItem],
        replace: bool,
    ) -> Result<VaultImported, DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        let mut done = VaultImported::default();
        for item in items {
            let old: Option<String> = change
                .prepare_cached("SELECT id FROM vault_item WHERE name = ?1 AND removed_at IS NULL")?
                .query_row([&item.name], |row| row.get(0))
                .optional()?;
            match old {
                Some(_) if !replace => done.kept += 1,
                Some(id) => {
                    let sealed = seal(key, &id, item.value.as_deref())?;
                    change.execute(
                        "UPDATE vault_item SET sealed = ?2, note = ?3, domains = ?4, enabled = ?5,
                                store = NULL, place = NULL, updated_at = ?6
                         WHERE id = ?1",
                        params![
                            id,
                            sealed,
                            item.note,
                            serde_json::to_string(&item.domains)?,
                            item.enabled,
                            now()
                        ],
                    )?;
                    done.replaced += 1;
                }
                None => {
                    let id = random_id()?;
                    let sealed = seal(key, &id, item.value.as_deref())?;
                    insert(&change, &id, sealed, item)?;
                    done.added += 1;
                }
            }
        }
        change.commit()?;
        Ok(done)
    }

    /// Makes an item read from an external store. The value stored here is deleted.
    pub fn set_vault_link(&self, id: &str, link: &VaultLink) -> Result<(), DbError> {
        let found = self.lock().execute(
            "UPDATE vault_item SET sealed = NULL, store = ?2, place = ?3, updated_at = ?4
             WHERE id = ?1 AND removed_at IS NULL",
            params![id, link.store, link.place, now()],
        )?;
        exists(found)?;
        self.flush()
    }

    /// Needs no key, since names and notes are not encrypted. `NoVaultItem` when the item was deleted.
    pub fn change_vault_item(&self, id: &str, change: &VaultChange) -> Result<(), DbError> {
        let domains = change
            .domains
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let found = self
            .lock()
            .execute(
                "UPDATE vault_item SET name = coalesce(?2, name), note = coalesce(?3, note),
                        domains = coalesce(?4, domains), enabled = coalesce(?5, enabled),
                        updated_at = ?6
                 WHERE id = ?1 AND removed_at IS NULL",
                params![id, change.name, change.note, domains, change.enabled, now()],
            )
            .map_err(|error| taken(error, change.name.as_deref().unwrap_or_default()))?;
        exists(found)
    }

    /// `None` removes the value and keeps the item. An item read from an external store stops doing so.
    /// `NoVaultItem` when the item was deleted.
    pub fn set_vault_value(&self, key: &Key, id: &str, value: Option<&str>) -> Result<(), DbError> {
        let sealed = seal(key, id, value)?;
        let found = self.lock().execute(
            "UPDATE vault_item SET sealed = ?2, store = NULL, place = NULL, updated_at = ?3
             WHERE id = ?1 AND removed_at IS NULL",
            params![id, sealed, now()],
        )?;
        exists(found)
    }

    /// Sets a value by name, adding the item when missing. Returns the item's host list.
    pub fn put_vault_value(
        &self,
        key: &Key,
        name: &str,
        value: &str,
    ) -> Result<Vec<String>, DbError> {
        if let Some(item) = self.vault_item(name)? {
            if item.link.is_some() {
                return Err(DbError::Linked(item.name));
            }
            self.set_vault_value(key, &item.id, Some(value))?;
            return Ok(item.domains);
        }
        let new = NewVaultItem {
            name: name.to_owned(),
            value: Some(value.to_owned()),
            enabled: true,
            ..NewVaultItem::default()
        };
        self.add_vault_item(key, &new)?;
        Ok(vec![])
    }

    /// Mark of the stored value, changed on every write. A copy keeps it to know when it is stale.
    pub fn vault_mark(&self, id: &str) -> Result<Option<String>, DbError> {
        let sealed: Option<Option<Vec<u8>>> = self
            .lock()
            .prepare_cached("SELECT sealed FROM vault_item WHERE id = ?1 AND removed_at IS NULL")?
            .query_row([id], |row| row.get(0))
            .optional()?;
        Ok(sealed.flatten().map(|sealed| {
            let mut hasher = DefaultHasher::new();
            sealed.hash(&mut hasher);
            format!("{:016x}", hasher.finish())
        }))
    }

    /// `None` when the item is empty. `NoVaultItem` when it was deleted.
    pub fn vault_value(&self, key: &Key, id: &str) -> Result<Option<String>, DbError> {
        let sealed: Option<Option<Vec<u8>>> = self
            .lock()
            .prepare_cached("SELECT sealed FROM vault_item WHERE id = ?1 AND removed_at IS NULL")?
            .query_row([id], |row| row.get(0))
            .optional()?;
        sealed
            .ok_or(DbError::NoVaultItem)?
            .map(|sealed| key.open(&place(id), &sealed))
            .transpose()
    }

    pub fn touch_vault_item(&self, id: &str) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE vault_item SET used_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        Ok(())
    }

    /// Recoverable with `restore_vault_items` until the next launch.
    pub fn remove_vault_items(&self, ids: &[String]) -> Result<(), DbError> {
        self.mark_removed(ids, Some(now()))
    }

    /// All or nothing. `NoVaultItem` when one was purged.
    pub fn restore_vault_items(&self, ids: &[String]) -> Result<(), DbError> {
        self.mark_removed(ids, None)
    }

    fn mark_removed(&self, ids: &[String], at: Option<i64>) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        for id in ids {
            let name: Option<String> = change
                .query_row("SELECT name FROM vault_item WHERE id = ?1", [id], |row| {
                    row.get(0)
                })
                .optional()?;
            let found = change
                .execute(
                    "UPDATE vault_item SET removed_at = ?2 WHERE id = ?1",
                    params![id, at],
                )
                .map_err(|error| taken(error, name.as_deref().unwrap_or_default()))?;
            if at.is_none() {
                exists(found)?;
            }
        }
        change.commit()?;
        Ok(())
    }

    /// Purges items removed in the previous session.
    pub(crate) fn purge_vault(&self) -> Result<(), DbError> {
        let connection = self.lock();
        connection.execute("DELETE FROM vault_item WHERE removed_at IS NOT NULL", [])?;
        connection.execute("DELETE FROM vault_store WHERE removed_at IS NOT NULL", [])?;
        Ok(())
    }
}

fn exists(changed: usize) -> Result<(), DbError> {
    if changed == 0 {
        return Err(DbError::NoVaultItem);
    }
    Ok(())
}

fn taken(error: rusqlite::Error, name: &str) -> DbError {
    match error.sqlite_error_code() {
        Some(ErrorCode::ConstraintViolation) => DbError::NameTaken(name.to_owned()),
        _ => error.into(),
    }
}

fn insert(
    connection: &Connection,
    id: &str,
    sealed: Option<Vec<u8>>,
    new: &NewVaultItem,
) -> Result<(), DbError> {
    let link = new.link.as_ref();
    connection
        .execute(
            "INSERT INTO vault_item
                 (id, name, sealed, note, domains, enabled, updated_at, store, place)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                id,
                new.name,
                sealed,
                new.note,
                serde_json::to_string(&new.domains)?,
                new.enabled,
                now(),
                link.map(|link| &link.store),
                link.map(|link| &link.place),
            ],
        )
        .map_err(|error| taken(error, &new.name))?;
    Ok(())
}

pub(super) fn taken_store(error: rusqlite::Error, name: &str) -> DbError {
    match error.sqlite_error_code() {
        Some(ErrorCode::ConstraintViolation) => DbError::StoreNameTaken(name.to_owned()),
        _ => error.into(),
    }
}

fn seal(key: &Key, id: &str, value: Option<&str>) -> Result<Option<Vec<u8>>, DbError> {
    value.map(|value| key.seal(&place(id), value)).transpose()
}

/// Keyed by ID rather than name, so renaming needs no unlock.
fn place(id: &str) -> String {
    format!("vault item\n{id}")
}

pub(super) fn random_id() -> Result<String, DbError> {
    let mut bytes = [0; 12];
    rand_bytes(&mut bytes).map_err(|_| DbError::Unsealable)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

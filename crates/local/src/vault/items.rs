use std::hash::{DefaultHasher, Hash, Hasher};

use openssl::rand::rand_bytes;
use rusqlite::{ErrorCode, OptionalExtension, Row, params};

use crate::{Db, DbError, Key, now};

/// Một mục trong két. Không kèm giá trị.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultItem {
    pub id: String,
    pub name: String,
    pub note: String,
    /// Chỉ được gửi tới những máy này. Trống là gửi đi đâu cũng được.
    pub domains: Vec<String>,
    pub enabled: bool,
    pub has_value: bool,
    pub used_at: Option<i64>,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Default)]
pub struct NewVaultItem {
    pub name: String,
    pub value: Option<String>,
    pub note: String,
    pub domains: Vec<String>,
    pub enabled: bool,
}

/// Phần nào `None` thì giữ nguyên.
#[derive(Clone, Debug, Default)]
pub struct VaultChange {
    pub name: Option<String>,
    pub note: Option<String>,
    pub domains: Option<Vec<String>>,
    pub enabled: Option<bool>,
}

const COLUMNS: &str = "id, name, note, domains, enabled, sealed IS NOT NULL, used_at, updated_at";

fn read(row: &Row<'_>) -> rusqlite::Result<VaultItem> {
    let domains: String = row.get(3)?;
    Ok(VaultItem {
        id: row.get(0)?,
        name: row.get(1)?,
        note: row.get(2)?,
        // Danh sách hỏng mà coi là trống thì giá trị được gửi đi mọi nơi.
        domains: serde_json::from_str(&domains).unwrap_or_else(|_| vec!["không-rõ.invalid".into()]),
        enabled: row.get(4)?,
        has_value: row.get(5)?,
        used_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

impl Db {
    /// Theo thứ tự tên.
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

    /// Trả về ID của mục mới.
    pub fn add_vault_item(&self, key: &Key, new: &NewVaultItem) -> Result<String, DbError> {
        let id = random_id()?;
        let sealed = seal(key, &id, new.value.as_deref())?;
        self.lock()
            .execute(
                "INSERT INTO vault_item (id, name, sealed, note, domains, enabled, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    id,
                    new.name,
                    sealed,
                    new.note,
                    serde_json::to_string(&new.domains)?,
                    new.enabled,
                    now()
                ],
            )
            .map_err(|error| taken(error, &new.name))?;
        Ok(id)
    }

    /// Không cần khóa, vì tên và ghi chú không nằm trong bản mã. `NoVaultItem` khi mục đã bị xóa.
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

    /// `None` là bỏ giá trị, mục vẫn còn. `NoVaultItem` khi mục đã bị xóa.
    pub fn set_vault_value(&self, key: &Key, id: &str, value: Option<&str>) -> Result<(), DbError> {
        let sealed = seal(key, id, value)?;
        let found = self.lock().execute(
            "UPDATE vault_item SET sealed = ?2, updated_at = ?3
             WHERE id = ?1 AND removed_at IS NULL",
            params![id, sealed, now()],
        )?;
        exists(found)
    }

    /// Đặt giá trị theo tên, chưa có mục thì thêm. Trả về danh sách máy của mục đó.
    pub fn put_vault_value(
        &self,
        key: &Key,
        name: &str,
        value: &str,
    ) -> Result<Vec<String>, DbError> {
        if let Some(item) = self.vault_item(name)? {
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

    /// `None` khi mục còn trống. `NoVaultItem` khi mục đã bị xóa.
    /// Dấu nhận ra giá trị đang lưu, đổi mỗi khi nó được ghi lại. Bản chép giữ dấu này để biết mình
    /// đã cũ.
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

    /// Còn đưa về được bằng `restore_vault_items` tới lần mở app sau.
    pub fn remove_vault_items(&self, ids: &[String]) -> Result<(), DbError> {
        self.mark_removed(ids, Some(now()))
    }

    /// Được hết hoặc không gì cả. `NoVaultItem` khi có mục đã bị xóa hẳn.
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

    /// Xóa hẳn những mục đã bỏ ở lần mở trước.
    pub(crate) fn purge_vault(&self) -> Result<(), DbError> {
        self.lock()
            .execute("DELETE FROM vault_item WHERE removed_at IS NOT NULL", [])?;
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

fn seal(key: &Key, id: &str, value: Option<&str>) -> Result<Option<Vec<u8>>, DbError> {
    value.map(|value| key.seal(&place(id), value)).transpose()
}

/// Theo ID chứ không theo tên, nên đổi tên không cần mở két.
fn place(id: &str) -> String {
    format!("vault item\n{id}")
}

fn random_id() -> Result<String, DbError> {
    let mut bytes = [0; 12];
    rand_bytes(&mut bytes).map_err(|_| DbError::Unsealable)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

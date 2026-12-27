use openssl::sha::sha256;
use rusqlite::{Connection, params};

use crate::{Db, DbError, now};

/// Một nơi có script được đọc két mà không phải hỏi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultGrant {
    pub workspace: String,
    /// ID collection, hoặc ID của request không nằm trong collection nào.
    pub owner: String,
    /// Tên lúc đồng ý, để còn hiện được khi workspace đó không mở.
    pub name: String,
    pub at: i64,
}

impl Db {
    /// Mới đồng ý đứng trước.
    pub fn vault_grants(&self) -> Result<Vec<VaultGrant>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT workspace, owner, name, at FROM vault_grant ORDER BY at DESC, name",
        )?;
        let rows = query.query_map([], |row| {
            Ok(VaultGrant {
                workspace: row.get(0)?,
                owner: row.get(1)?,
                name: row.get(2)?,
                at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn has_vault_grant(&self, workspace: &str, owner: &str) -> Result<bool, DbError> {
        Ok(self
            .lock()
            .prepare_cached("SELECT 1 FROM vault_grant WHERE workspace = ?1 AND owner = ?2")?
            .exists([workspace, owner])?)
    }

    /// Đồng ý cho đúng những script này. Đồng ý lần sau thay lần trước.
    pub fn grant_vault(
        &self,
        workspace: &str,
        owner: &str,
        name: &str,
        scripts: &[String],
    ) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        revoke(&change, workspace, owner)?;
        change.execute(
            "INSERT INTO vault_grant (workspace, owner, name, at) VALUES (?1, ?2, ?3, ?4)",
            params![workspace, owner, name, now()],
        )?;
        for script in scripts {
            learn(&change, workspace, owner, script)?;
        }
        change.commit()?;
        Ok(())
    }

    pub fn revoke_vault(&self, workspace: &str, owner: &str) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        revoke(&change, workspace, owner)?;
        change.commit()?;
        Ok(())
    }

    pub fn allows_vault_script(
        &self,
        workspace: &str,
        owner: &str,
        script: &str,
    ) -> Result<bool, DbError> {
        Ok(self
            .lock()
            .prepare_cached(
                "SELECT 1 FROM vault_grant_script
                 WHERE workspace = ?1 AND owner = ?2 AND script = ?3",
            )?
            .exists([workspace, owner, &hash(script)])?)
    }

    /// Thêm một script vào nơi đã được đồng ý, khi chính người dùng vừa sửa nó trong app.
    pub fn learn_vault_script(
        &self,
        workspace: &str,
        owner: &str,
        script: &str,
    ) -> Result<(), DbError> {
        learn(&self.lock(), workspace, owner, script)
    }
}

fn revoke(connection: &Connection, workspace: &str, owner: &str) -> Result<(), DbError> {
    for table in ["vault_grant", "vault_grant_script"] {
        connection.execute(
            &format!("DELETE FROM {table} WHERE workspace = ?1 AND owner = ?2"),
            [workspace, owner],
        )?;
    }
    Ok(())
}

fn learn(
    connection: &Connection,
    workspace: &str,
    owner: &str,
    script: &str,
) -> Result<(), DbError> {
    connection.execute(
        "INSERT INTO vault_grant_script (workspace, owner, script) VALUES (?1, ?2, ?3)
         ON CONFLICT DO NOTHING",
        [workspace, owner, &hash(script)],
    )?;
    Ok(())
}

pub(crate) fn hash(script: &str) -> String {
    sha256(script.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

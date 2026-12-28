use openssl::sha::sha256;
use rusqlite::{Connection, params};

use crate::{Db, DbError, now};

/// A place whose scripts may read the vault without asking.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultGrant {
    pub workspace: String,
    /// Collection ID, or the ID of a request outside any collection.
    pub owner: String,
    /// Name at the time of consent, to show when that workspace is not open.
    pub name: String,
    pub at: i64,
}

impl Db {
    /// Newest consent first.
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

    /// Allows exactly these scripts. A later consent replaces the earlier one.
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

    /// Adds a script to an allowed place when the user just edited it in the app.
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

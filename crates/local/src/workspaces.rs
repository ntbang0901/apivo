use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::{Db, DbError, Key, now, secrets::place, tokens};

/// A workspace that has been opened on this machine.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceRow {
    /// Key of all data on this machine. Usually equals `manifest`.
    pub id: String,
    /// The ID written in `s1post.yaml`.
    pub manifest: String,
    pub path: String,
    pub name: String,
    pub opened_at: i64,
    pub starred: bool,
    pub archived_at: Option<i64>,
    /// `false` when the user removed it from the list.
    pub listed: bool,
    /// Colour used only on this machine.
    pub look: Option<Value>,
}

/// What this machine keeps for a workspace that its directory does not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
pub struct LocalData {
    pub secrets: u32,
    pub drafts: u32,
    pub history: u32,
    pub trash: u32,
}

/// Rows that change owner when part of one workspace moves to another.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Handover {
    pub history: Vec<i64>,
    /// Monitor runs not included.
    pub runs: Vec<i64>,
    /// Monitor IDs that move, with their results and runs.
    pub monitors: Vec<String>,
    /// Draft IDs that move; `Some` also sets the draft's `parent` to that value.
    pub drafts: Vec<(String, Option<Value>)>,
    /// Signed-in tokens, the one to prefer first.
    pub tokens: Vec<String>,
    pub environments: Vec<String>,
    /// Old and new owner names of secret values.
    pub owners: Vec<(String, String)>,
    /// Old and new mock IDs: runs and `pm.state` follow.
    pub mocks: Vec<(String, String)>,
}

/// Workspace secrets are owned by names like `values/<workspace>/<variable scope>`.
const OWNED: &str = "instr(owner || '/', '/' || ?1 || '/') > 0";
/// Asks the database itself, so a table added later is not missed when deleting a workspace.
const TABLES_BY_WORKSPACE: &str = "SELECT t.name FROM sqlite_master t, pragma_table_info(t.name) c
    WHERE t.type = 'table' AND t.sql NOT LIKE 'CREATE VIRTUAL%' AND c.name = 'workspace'";

impl Db {
    pub fn remember_workspace(
        &self,
        id: &str,
        manifest: &str,
        path: &str,
        name: &str,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT INTO workspace (id, manifest, path, name, opened_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (id) DO UPDATE SET manifest = ?2, path = ?3, name = ?4, opened_at = ?5,
             listed = 1",
            params![id, manifest, path, name, now()],
        )?;
        Ok(())
    }

    /// Last opened first, including archived and unlisted ones.
    pub fn workspaces(&self) -> Result<Vec<WorkspaceRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT id, manifest, path, name, opened_at, starred, archived_at, listed, look
             FROM workspace ORDER BY opened_at DESC, rowid DESC",
        )?;
        let rows = query.query_map([], read)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn workspace(&self, id: &str) -> Result<Option<WorkspaceRow>, DbError> {
        Ok(self.workspaces()?.into_iter().find(|row| row.id == id))
    }

    pub fn rename_workspace(&self, id: &str, name: &str) -> Result<(), DbError> {
        self.change(
            "UPDATE workspace SET name = ?2 WHERE id = ?1",
            params![id, name],
        )
    }

    pub fn place_workspace(&self, id: &str, path: &str) -> Result<(), DbError> {
        self.change(
            "UPDATE workspace SET path = ?2 WHERE id = ?1",
            params![id, path],
        )
    }

    pub fn star_workspace(&self, id: &str, starred: bool) -> Result<(), DbError> {
        self.change(
            "UPDATE workspace SET starred = ?2 WHERE id = ?1",
            params![id, starred],
        )
    }

    /// Archiving only hides it from lists. Files and local data stay.
    pub fn archive_workspace(&self, id: &str, archived: bool) -> Result<(), DbError> {
        self.change(
            "UPDATE workspace SET archived_at = ?2 WHERE id = ?1",
            params![id, archived.then(now)],
        )
    }

    pub fn paint_workspace(&self, id: &str, look: Option<&Value>) -> Result<(), DbError> {
        self.change(
            "UPDATE workspace SET look = ?2 WHERE id = ?1",
            params![id, look.map(Value::to_string)],
        )
    }

    /// Removes it from the opened list. The user's directory and local data are untouched, so
    /// reopening it restores everything.
    pub fn list_workspace(&self, id: &str, listed: bool) -> Result<(), DbError> {
        self.change(
            "UPDATE workspace SET listed = ?2 WHERE id = ?1",
            params![id, listed],
        )
    }

    pub fn local_data(&self, id: &str) -> Result<LocalData, DbError> {
        let connection = self.lock();
        let count = |table: &str, filter: &str| {
            let query = format!("SELECT count(*) FROM {table} WHERE {filter}");
            connection.query_row(&query, [id], |row| row.get(0))
        };
        Ok(LocalData {
            secrets: count("secret", OWNED)?,
            drafts: count("draft", "workspace = ?1")?,
            history: count("history", "workspace = ?1")?,
            trash: count("trash", "workspace = ?1")?,
        })
    }

    /// Sends still in history.
    pub fn history_ids(&self, workspace: &str) -> Result<Vec<i64>, DbError> {
        self.visible_ids("history WHERE removed_at IS NULL", workspace)
    }

    /// Runs still listed. Monitor runs only move with their monitor.
    pub fn run_ids(&self, workspace: &str) -> Result<Vec<i64>, DbError> {
        self.visible_ids(
            "run WHERE monitor IS NULL AND removed_at IS NULL",
            workspace,
        )
    }

    fn visible_ids(&self, rows: &str, workspace: &str) -> Result<Vec<i64>, DbError> {
        let connection = self.lock();
        let query = format!("SELECT id FROM {rows} AND workspace = ?1 ORDER BY id");
        let mut query = connection.prepare(&query)?;
        let rows = query.query_map([workspace], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Changes owner in one transaction: any failure changes no row. Call again with `from` and `to`
    /// swapped to hand back.
    pub fn hand_over(&self, from: &str, to: &str, what: &Handover) -> Result<(), DbError> {
        let mut sealed = !what.tokens.is_empty();
        for (owner, _) in &what.owners {
            sealed |= !self.secrets(owner)?.is_empty();
        }
        // Get the key before holding the connection, since the OS may be waiting for the user.
        let key = sealed.then(|| self.key()).transpose()?;
        let mut connection = self.lock();
        let change = connection.transaction()?;
        for (table, ids) in [("history", &what.history), ("run", &what.runs)] {
            let query =
                format!("UPDATE {table} SET workspace = ?2 WHERE workspace = ?1 AND id = ?3");
            for id in ids {
                change.execute(&query, params![from, to, id])?;
            }
        }
        for monitor in &what.monitors {
            for table in ["monitor", "monitor_point", "run"] {
                let query = format!(
                    "UPDATE OR REPLACE {table} SET workspace = ?2 WHERE workspace = ?1 AND monitor = ?3"
                );
                change.execute(&query, params![from, to, monitor])?;
            }
        }
        for (id, parent) in &what.drafts {
            move_draft(&change, from, to, id, parent.as_ref())?;
        }
        for environment in &what.environments {
            change.execute(
                "UPDATE OR REPLACE env_file SET workspace = ?2
                 WHERE workspace = ?1 AND environment = ?3",
                params![from, to, environment],
            )?;
        }
        for (old, new) in &what.mocks {
            for (table, column) in [("mock_run", "owner"), ("mock_state", "mock")] {
                let query = format!(
                    "UPDATE OR REPLACE {table} SET workspace = ?2, {column} = ?4
                     WHERE workspace = ?1 AND {column} = ?3"
                );
                change.execute(&query, params![from, to, old, new])?;
            }
        }
        if let Some(key) = key {
            for (old, new) in &what.owners {
                reseal(&change, key, old, new, None)?;
            }
            move_tokens(&change, key, from, to, &what.tokens)?;
        }
        change.commit()?;
        Ok(())
    }

    /// Deletes everything this machine keeps for the workspace, secrets included.
    pub fn erase_workspace(&self, id: &str) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        erase(&change, id)?;
        change.commit()?;
        Ok(())
    }

    fn change(&self, query: &str, values: impl rusqlite::Params) -> Result<(), DbError> {
        self.lock().execute(query, values)?;
        Ok(())
    }
}

fn move_draft(
    connection: &Connection,
    from: &str,
    to: &str,
    id: &str,
    parent: Option<&Value>,
) -> Result<(), DbError> {
    let text: Option<String> = connection
        .query_row(
            "SELECT draft FROM draft WHERE workspace = ?1 AND id = ?2",
            [from, id],
            |row| row.get(0),
        )
        .optional()?;
    // The draft may have just been saved to a file, leaving nothing to move.
    let Some(text) = text else { return Ok(()) };
    let mut draft: Value = serde_json::from_str(&text)?;
    if let (Some(parent), Some(fields)) = (parent, draft.as_object_mut()) {
        fields.insert("parent".into(), parent.clone());
    }
    connection.execute(
        "UPDATE draft SET workspace = ?3, draft = ?4 WHERE workspace = ?1 AND id = ?2",
        params![from, id, to, draft.to_string()],
    )?;
    Ok(())
}

/// The seal includes the owner name, so changing owner means resealing. `only` names one value; empty
/// reseals every value of the old owner.
fn reseal(
    connection: &Connection,
    key: &Key,
    old: &str,
    new: &str,
    only: Option<&str>,
) -> Result<(), DbError> {
    let rows: Vec<(String, Vec<u8>)> = connection
        .prepare("SELECT name, sealed FROM secret WHERE owner = ?1 AND (?2 IS NULL OR name = ?2)")?
        .query_map(params![old, only], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (name, sealed) in rows {
        let value = key.open(&place(old, &name), &sealed)?;
        connection.execute(
            "UPDATE OR REPLACE secret SET owner = ?3, sealed = ?4 WHERE owner = ?1 AND name = ?2",
            params![old, name, new, key.seal(&place(new, &name), &value)?],
        )?;
    }
    Ok(())
}

fn move_tokens(
    connection: &Connection,
    key: &Key,
    from: &str,
    to: &str,
    ids: &[String],
) -> Result<(), DbError> {
    let (old, new) = (tokens::owner(from), tokens::owner(to));
    for id in ids {
        // Each configuration has one token in use, and the receiver keeps its own.
        connection.execute(
            "UPDATE token SET workspace = ?2, active = active AND NOT EXISTS (
                 SELECT 1 FROM token other
                 WHERE other.workspace = ?2 AND other.config = token.config AND other.active
             ) WHERE workspace = ?1 AND id = ?3",
            [from, to, id],
        )?;
        reseal(connection, key, &old, &new, Some(id))?;
    }
    for id in ids {
        tokens::use_if_none(connection, to, id)?;
    }
    Ok(())
}

fn erase(connection: &Connection, id: &str) -> Result<(), DbError> {
    let tables: Vec<String> = connection
        .prepare(TABLES_BY_WORKSPACE)?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    for table in tables {
        connection.execute(&format!("DELETE FROM {table} WHERE workspace = ?1"), [id])?;
    }
    connection.execute(&format!("DELETE FROM secret WHERE {OWNED}"), [id])?;
    connection.execute("DELETE FROM workspace WHERE id = ?1", [id])?;
    Ok(())
}

fn read(row: &Row<'_>) -> rusqlite::Result<WorkspaceRow> {
    let id: String = row.get(0)?;
    let manifest: String = row.get(1)?;
    let look: Option<String> = row.get(8)?;
    Ok(WorkspaceRow {
        manifest: if manifest.is_empty() {
            id.clone()
        } else {
            manifest
        },
        id,
        path: row.get(2)?,
        name: row.get(3)?,
        opened_at: row.get(4)?,
        starred: row.get(5)?,
        archived_at: row.get(6)?,
        listed: row.get(7)?,
        // A damaged colour counts as none chosen, which beats a list that cannot be shown.
        look: look.and_then(|text| serde_json::from_str(&text).ok()),
    })
}

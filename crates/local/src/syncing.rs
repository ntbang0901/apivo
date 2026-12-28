//! What syncing remembers. Content is stored as text; its meaning belongs to the caller.

use rusqlite::{OptionalExtension, Transaction, params};

use crate::{Db, DbError, now};

/// Sync log rows kept per workspace.
const LOG_KEPT: i64 = 500;

/// A workspace connected to a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncLink {
    pub workspace: String,
    pub remote: String,
    pub account: String,
    pub remote_workspace: String,
    /// `auto` hay `manual`.
    pub mode: String,
    /// Git branch at the last sync.
    pub branch: Option<String>,
    pub cursor: i64,
    pub seen: i64,
    pub view: String,
    pub chain: String,
    /// Paused by the user.
    pub paused: bool,
    pub synced_at: Option<i64>,
}

/// One row of a sync table. `key` is an item ID or a conflict code.
#[derive(Clone, Debug, PartialEq)]
pub enum SyncRow {
    Head {
        cursor: i64,
        seen: i64,
        view: String,
        chain: String,
    },
    Base {
        item: String,
        kind: String,
        parent: Option<String>,
        position: i64,
        digest: Vec<u8>,
        content: String,
        content_rev: i64,
        place_rev: i64,
        deleted: bool,
    },
    /// Where the file is; changes only this column.
    Path {
        item: String,
        path: Option<String>,
    },
    Applying {
        item: String,
        before: Option<String>,
        result: Option<String>,
        base: Option<String>,
    },
    Held {
        item: String,
        reason: String,
        remote: String,
    },
    Outbox {
        id: String,
        body: String,
    },
    Question {
        id: String,
        item: String,
        body: String,
        seq: i64,
        settled: bool,
        settled_on: Option<i64>,
        unsent: bool,
        own: bool,
    },
    Refused {
        item: String,
        why: String,
        content: Option<String>,
        parent: Option<String>,
    },
    NoBase(String),
    NoApplying(String),
    NoHeld(String),
    NoOutbox,
    NoQuestion(String),
    /// Drops the item's rejection rows with exactly this reason.
    NoRefused {
        item: String,
        why: String,
    },
    /// Drops every rejection row with this reason.
    ClearRefused {
        why: String,
    },
}

/// Every row of one workspace.
#[derive(Debug, Default)]
pub struct SyncRows {
    pub rows: Vec<SyncRow>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogRow {
    pub id: i64,
    pub at: i64,
    pub what: String,
    pub item: String,
    pub kind: String,
    pub name: String,
    pub by: String,
}

const LINK: &str = "workspace, remote, account, remote_workspace, mode, branch, cursor, seen, view, chain, paused, synced_at";

fn link(row: &rusqlite::Row<'_>) -> rusqlite::Result<SyncLink> {
    Ok(SyncLink {
        workspace: row.get(0)?,
        remote: row.get(1)?,
        account: row.get(2)?,
        remote_workspace: row.get(3)?,
        mode: row.get(4)?,
        branch: row.get(5)?,
        cursor: row.get(6)?,
        seen: row.get(7)?,
        view: row.get(8)?,
        chain: row.get(9)?,
        paused: row.get::<_, Option<String>>(10)?.is_some(),
        synced_at: row.get(11)?,
    })
}

impl Db {
    pub fn sync_links(&self) -> Result<Vec<SyncLink>, DbError> {
        let connection = self.lock();
        let mut query = connection
            .prepare_cached(&format!("SELECT {LINK} FROM sync_link ORDER BY workspace"))?;
        let rows = query.query_map([], link)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn sync_link(&self, workspace: &str) -> Result<Option<SyncLink>, DbError> {
        let found = self
            .lock()
            .prepare_cached(&format!(
                "SELECT {LINK} FROM sync_link WHERE workspace = ?1"
            ))?
            .query_row([workspace], link)
            .optional()?;
        Ok(found)
    }

    /// Connects anew, forgetting everything from the previous connection.
    pub fn connect_sync(&self, new: &SyncLink) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        forget(&change, &new.workspace)?;
        change.execute(
            "INSERT INTO sync_link (workspace, remote, account, remote_workspace, mode, branch,
                                    cursor, seen, view, chain)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                new.workspace,
                new.remote,
                new.account,
                new.remote_workspace,
                new.mode,
                new.branch,
                new.cursor,
                new.seen,
                new.view,
                new.chain
            ],
        )?;
        change.commit()?;
        Ok(())
    }

    /// Disconnects: deletes the workspace's rows and touches no file.
    pub fn disconnect_sync(&self, workspace: &str) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        forget(&change, workspace)?;
        change.commit()?;
        Ok(())
    }

    pub fn set_sync_mode(&self, workspace: &str, mode: &str) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE sync_link SET mode = ?2 WHERE workspace = ?1",
            [workspace, mode],
        )?;
        Ok(())
    }

    pub fn pause_sync(&self, workspace: &str, paused: bool) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE sync_link SET paused = ?2 WHERE workspace = ?1",
            params![workspace, paused.then_some("user")],
        )?;
        Ok(())
    }

    /// Now matches the server, on this Git branch if the workspace is a repository.
    pub fn synced(&self, workspace: &str, branch: Option<&str>) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE sync_link SET synced_at = ?2, branch = ?3 WHERE workspace = ?1",
            params![workspace, now(), branch],
        )?;
        Ok(())
    }

    /// Every stored row, to rebuild the state.
    pub fn sync_rows(&self, workspace: &str) -> Result<SyncRows, DbError> {
        let connection = self.lock();
        let mut rows = vec![];
        let mut collect = |sql: &str, read: fn(&rusqlite::Row<'_>) -> rusqlite::Result<SyncRow>| {
            let mut query = connection.prepare_cached(sql)?;
            for row in query.query_map([workspace], read)? {
                rows.push(row?);
            }
            Ok::<_, DbError>(())
        };
        collect(
            "SELECT cursor, seen, view, chain FROM sync_link WHERE workspace = ?1",
            |r| {
                Ok(SyncRow::Head {
                    cursor: r.get(0)?,
                    seen: r.get(1)?,
                    view: r.get(2)?,
                    chain: r.get(3)?,
                })
            },
        )?;
        collect(
            "SELECT item, kind, parent, position, digest, content, content_rev, place_rev, deleted
             FROM sync_base WHERE workspace = ?1",
            |r| {
                Ok(SyncRow::Base {
                    item: r.get(0)?,
                    kind: r.get(1)?,
                    parent: r.get(2)?,
                    position: r.get(3)?,
                    digest: r.get(4)?,
                    content: r.get(5)?,
                    content_rev: r.get(6)?,
                    place_rev: r.get(7)?,
                    deleted: r.get(8)?,
                })
            },
        )?;
        collect(
            "SELECT item, path FROM sync_base WHERE workspace = ?1 AND path IS NOT NULL",
            |r| {
                Ok(SyncRow::Path {
                    item: r.get(0)?,
                    path: r.get(1)?,
                })
            },
        )?;
        collect(
            "SELECT item, before, result, base FROM sync_applying WHERE workspace = ?1",
            |r| {
                Ok(SyncRow::Applying {
                    item: r.get(0)?,
                    before: r.get(1)?,
                    result: r.get(2)?,
                    base: r.get(3)?,
                })
            },
        )?;
        collect(
            "SELECT item, reason, remote FROM sync_held WHERE workspace = ?1",
            |r| {
                Ok(SyncRow::Held {
                    item: r.get(0)?,
                    reason: r.get(1)?,
                    remote: r.get(2)?,
                })
            },
        )?;
        collect(
            "SELECT id, body FROM sync_outbox WHERE workspace = ?1",
            |r| {
                Ok(SyncRow::Outbox {
                    id: r.get(0)?,
                    body: r.get(1)?,
                })
            },
        )?;
        collect(
            "SELECT id, item, body, seq, settled, settled_on, unsent, own
             FROM sync_question WHERE workspace = ?1",
            |r| {
                Ok(SyncRow::Question {
                    id: r.get(0)?,
                    item: r.get(1)?,
                    body: r.get(2)?,
                    seq: r.get(3)?,
                    settled: r.get(4)?,
                    settled_on: r.get(5)?,
                    unsent: r.get(6)?,
                    own: r.get(7)?,
                })
            },
        )?;
        collect(
            "SELECT item, why, content, parent FROM sync_refused WHERE workspace = ?1",
            |r| {
                Ok(SyncRow::Refused {
                    item: r.get(0)?,
                    why: r.get(1)?,
                    content: r.get(2)?,
                    parent: r.get(3)?,
                })
            },
        )?;
        Ok(SyncRows { rows })
    }

    /// One sync pass is one transaction.
    pub fn write_sync(&self, workspace: &str, rows: &[SyncRow]) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        for row in rows {
            write(&change, workspace, row)?;
        }
        change.commit()?;
        Ok(())
    }

    pub fn add_sync_log(&self, workspace: &str, rows: &[LogRow]) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        for row in rows {
            change
                .prepare_cached(
                    "INSERT INTO sync_log (workspace, at, what, item, kind, name, by)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                )?
                .execute(params![
                    workspace, row.at, row.what, row.item, row.kind, row.name, row.by
                ])?;
        }
        change.execute(
            "DELETE FROM sync_log WHERE workspace = ?1 AND id <= (
                 SELECT id FROM sync_log WHERE workspace = ?1 ORDER BY id DESC LIMIT 1 OFFSET ?2)",
            params![workspace, LOG_KEPT],
        )?;
        change.commit()?;
        Ok(())
    }

    /// Newest first.
    pub fn sync_log(
        &self,
        workspace: &str,
        before: Option<i64>,
        limit: u32,
    ) -> Result<Vec<LogRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT id, at, what, item, kind, name, by FROM sync_log
             WHERE workspace = ?1 AND id < ?2 ORDER BY id DESC LIMIT ?3",
        )?;
        let rows = query.query_map(
            params![workspace, before.unwrap_or(i64::MAX), limit],
            |row| {
                Ok(LogRow {
                    id: row.get(0)?,
                    at: row.get(1)?,
                    what: row.get(2)?,
                    item: row.get(3)?,
                    kind: row.get(4)?,
                    name: row.get(5)?,
                    by: row.get(6)?,
                })
            },
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

fn forget(change: &Transaction<'_>, workspace: &str) -> Result<(), DbError> {
    for table in [
        "sync_base",
        "sync_applying",
        "sync_held",
        "sync_outbox",
        "sync_question",
        "sync_refused",
        "sync_log",
        "sync_link",
    ] {
        change.execute(
            &format!("DELETE FROM {table} WHERE workspace = ?1"),
            [workspace],
        )?;
    }
    Ok(())
}

fn write(change: &Transaction<'_>, workspace: &str, row: &SyncRow) -> Result<(), DbError> {
    let drop_row = |table: &str, column: &str, key: &str| {
        let sql = format!("DELETE FROM {table} WHERE workspace = ?1 AND {column} = ?2");
        change.prepare_cached(&sql)?.execute([workspace, key])?;
        Ok::<_, DbError>(())
    };
    match row {
        SyncRow::Head {
            cursor,
            seen,
            view,
            chain,
        } => {
            change
                .prepare_cached(
                    "UPDATE sync_link SET cursor = ?2, seen = ?3, view = ?4, chain = ?5
                     WHERE workspace = ?1",
                )?
                .execute(params![workspace, cursor, seen, view, chain])?;
        }
        SyncRow::Base {
            item,
            kind,
            parent,
            position,
            digest,
            content,
            content_rev,
            place_rev,
            deleted,
        } => {
            change
                .prepare_cached(
                    "INSERT INTO sync_base (workspace, item, kind, parent, position, digest,
                                            content, content_rev, place_rev, deleted)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                     ON CONFLICT (workspace, item) DO UPDATE SET kind = ?3, parent = ?4,
                         position = ?5, digest = ?6, content = ?7, content_rev = ?8,
                         place_rev = ?9, deleted = ?10",
                )?
                .execute(params![
                    workspace,
                    item,
                    kind,
                    parent,
                    position,
                    digest,
                    content,
                    content_rev,
                    place_rev,
                    deleted
                ])?;
        }
        SyncRow::Path { item, path } => {
            change
                .prepare_cached(
                    "UPDATE sync_base SET path = ?3 WHERE workspace = ?1 AND item = ?2",
                )?
                .execute(params![workspace, item, path])?;
        }
        SyncRow::Applying {
            item,
            before,
            result,
            base,
        } => {
            change
                .prepare_cached(
                    "INSERT OR REPLACE INTO sync_applying (workspace, item, before, result, base)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )?
                .execute(params![workspace, item, before, result, base])?;
        }
        SyncRow::Held {
            item,
            reason,
            remote,
        } => {
            change
                .prepare_cached(
                    "INSERT OR REPLACE INTO sync_held (workspace, item, reason, remote)
                     VALUES (?1, ?2, ?3, ?4)",
                )?
                .execute([workspace, item, reason, remote])?;
        }
        SyncRow::Outbox { id, body } => {
            change
                .prepare_cached(
                    "INSERT OR REPLACE INTO sync_outbox (workspace, id, body) VALUES (?1, ?2, ?3)",
                )?
                .execute([workspace, id, body])?;
        }
        SyncRow::Question {
            id,
            item,
            body,
            seq,
            settled,
            settled_on,
            unsent,
            own,
        } => {
            change
                .prepare_cached(
                    "INSERT OR REPLACE INTO sync_question
                         (workspace, id, item, body, seq, settled, settled_on, unsent, own)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                )?
                .execute(params![
                    workspace, id, item, body, seq, settled, settled_on, unsent, own
                ])?;
        }
        SyncRow::Refused {
            item,
            why,
            content,
            parent,
        } => {
            change
                .prepare_cached(
                    "INSERT OR REPLACE INTO sync_refused (workspace, item, why, content, parent)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )?
                .execute(params![workspace, item, why, content, parent])?;
        }
        SyncRow::NoBase(item) => drop_row("sync_base", "item", item)?,
        SyncRow::NoApplying(item) => drop_row("sync_applying", "item", item)?,
        SyncRow::NoHeld(item) => drop_row("sync_held", "item", item)?,
        SyncRow::NoOutbox => {
            change
                .prepare_cached("DELETE FROM sync_outbox WHERE workspace = ?1")?
                .execute([workspace])?;
        }
        SyncRow::NoQuestion(id) => drop_row("sync_question", "id", id)?,
        SyncRow::ClearRefused { why } => {
            change
                .prepare_cached("DELETE FROM sync_refused WHERE workspace = ?1 AND why = ?2")?
                .execute([workspace, why])?;
        }
        SyncRow::NoRefused { item, why } => {
            change
                .prepare_cached(
                    "DELETE FROM sync_refused WHERE workspace = ?1 AND item = ?2 AND why = ?3",
                )?
                .execute([workspace, item, why])?;
        }
    }
    Ok(())
}

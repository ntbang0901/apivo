//! Forgets what is past its retention. Works in small batches so it does not block people pushing.

mod files;
mod foretell;

pub use foretell::would_forget;
use rusqlite::{OptionalExtension, params};

use super::{Store, Tx};
use crate::{clock::DAY, door::error::Trouble};

const ROWS: i64 = 500;
/// Expired or revoked sessions and keys are kept this many days longer for review.
const DEAD_KEYS: i64 = 30;

/// Retention, in days.
#[derive(Clone, Copy, Debug)]
pub struct Keep {
    pub history: i64,
    pub audit: i64,
}

/// Rows recording the first sequence number of each day, to find the cleanup mark later.
pub fn mark_day(tx: &Tx) -> Result<(), Trouble> {
    tx.db
        .prepare_cached("INSERT OR IGNORE INTO day (day, seq) SELECT ?1, seq FROM meta")?
        .execute([tx.now / DAY])?;
    Ok(())
}

pub async fn clean(store: &Store, keep: Keep) -> Result<(), Trouble> {
    let before = store
        .writer
        .run(move |tx| raise_floor(tx, keep.history))
        .await?;
    for step in FORGETTING {
        while store.writer.run(move |tx| step(tx, before)).await? > 0 {}
    }
    let removed = store
        .writer
        .run(move |tx| due_workspaces(tx, keep.history))
        .await?;
    for workspace in removed {
        loop {
            let id = workspace.clone();
            let gone = store.writer.run(move |tx| forget_workspace(tx, &id));
            if gone.await? {
                break;
            }
        }
    }
    let old_lines = move |tx: &Tx| forget_lines(tx, keep.audit);
    while store.writer.run(old_lines).await? > 0 {}
    store.writer.run(forget_keys).await?;
    files::sweep(store).await
}

/// One round of forgetting. Returns the number of rows deleted.
type Forgetting = fn(&Tx, i64) -> Result<usize, Trouble>;

/// The order matters: old answers first, then items, then old versions of what was forgotten.
const FORGETTING: [Forgetting; 6] = [
    forget_questions,
    files::hand_over,
    forget_items,
    files::forget_uses,
    forget_versions,
    forget_marks,
];

/// Forgets everything before sequence number `before` at once, without waiting for retention. For
/// tests of other crates, where cleanup has to happen exactly when the test wants it.
#[cfg(feature = "testing")]
pub fn forget_before(tx: &Tx, before: i64) -> Result<(), Trouble> {
    tx.db
        .execute("UPDATE meta SET floor = max(floor, ?1)", [before])?;
    for step in FORGETTING {
        while step(tx, before)? > 0 {}
    }
    Ok(())
}

/// Raise the mark before deleting: a machine pulling between two batches must see the new mark and
/// pull from the start.
fn raise_floor(tx: &Tx, history: i64) -> Result<i64, Trouble> {
    mark_day(tx)?;
    let oldest = tx.now / DAY - history;
    let before: Option<i64> = tx
        .db
        .query_row(
            "SELECT seq FROM day WHERE day >= ?1 ORDER BY day LIMIT 1",
            [oldest],
            |row| row.get(0),
        )
        .optional()?;
    let before = before.unwrap_or(0);
    tx.db
        .execute("UPDATE meta SET floor = max(floor, ?1)", [before])?;
    Ok(before)
}

fn forget_questions(tx: &Tx, before: i64) -> Result<usize, Trouble> {
    Ok(tx.db.execute(
        "DELETE FROM question WHERE (workspace, id) IN (
             SELECT workspace, id FROM question WHERE settled_at IS NOT NULL AND seq <= ?1 LIMIT ?2)",
        params![before, ROWS],
    )?)
}

/// Forgets deleted items. An item with a question is kept, and so is an outermost item something
/// still points to.
fn forget_items(tx: &Tx, before: i64) -> Result<usize, Trouble> {
    let gone: Vec<(String, String)> = tx
        .db
        .prepare(
            "SELECT workspace, id FROM item i WHERE deleted = 1 AND seq <= ?1
               AND NOT EXISTS (SELECT 1 FROM question q WHERE q.workspace = i.workspace AND q.item = i.id)
               AND (root <> id OR NOT EXISTS (
                   SELECT 1 FROM item c WHERE c.workspace = i.workspace AND c.root = i.id AND c.id <> i.id))
             LIMIT ?2",
        )?
        .query_map(params![before, ROWS], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (workspace, id) in &gone {
        tx.db
            .prepare_cached("DELETE FROM item WHERE workspace = ?1 AND id = ?2")?
            .execute([workspace, id])?;
        // Forgetting an item forgets its own grants, or they would apply to an item later recreated
        // with the same ID.
        tx.db
            .prepare_cached(
                "DELETE FROM role_grant WHERE scope = 'root' AND place = ?1 AND root = ?2",
            )?
            .execute([workspace, id])?;
    }
    Ok(gone.len())
}

/// Each item keeps its last version before the mark; a forgotten item keeps none. Pinned versions
/// are left alone.
fn forget_versions(tx: &Tx, before: i64) -> Result<usize, Trouble> {
    Ok(tx.db.execute(
        "DELETE FROM item_version WHERE (workspace, seq) IN (
             SELECT workspace, seq FROM item_version v
             WHERE (NOT EXISTS (SELECT 1 FROM item i WHERE i.workspace = v.workspace AND i.id = v.item)
                    OR (v.seq <= ?1 AND EXISTS (
                        SELECT 1 FROM item_version n WHERE n.workspace = v.workspace AND n.item = v.item
                          AND n.seq > v.seq AND n.seq <= ?1)))
               AND NOT EXISTS (SELECT 1 FROM version_pin p WHERE p.workspace = v.workspace AND p.seq = v.seq)
             LIMIT ?2)",
        params![before, ROWS],
    )?)
}

fn forget_marks(tx: &Tx, before: i64) -> Result<usize, Trouble> {
    let left = tx.db.execute(
        "DELETE FROM item_left WHERE (workspace, item, root) IN (
             SELECT workspace, item, root FROM item_left l
             WHERE seq <= ?1 OR NOT EXISTS (SELECT 1 FROM item i WHERE i.workspace = l.workspace AND i.id = l.item)
             LIMIT ?2)",
        params![before, ROWS],
    )?;
    let answers = tx.db.execute(
        "DELETE FROM push WHERE (workspace, account, id) IN (
             SELECT workspace, account, id FROM push WHERE seq <= ?1 LIMIT ?2)",
        params![before, ROWS],
    )?;
    Ok(left + answers)
}

fn due_workspaces(tx: &Tx, history: i64) -> Result<Vec<String>, Trouble> {
    let ids = tx
        .db
        .prepare("SELECT id FROM workspace WHERE removed_at < ?1")?
        .query_map([tx.now - history * DAY], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ids)
}

/// Removes one portion of a workspace. Returns true once nothing is left.
fn forget_workspace(tx: &Tx, workspace: &str) -> Result<bool, Trouble> {
    // Once cleanup has started it cannot be undone, see `workspaces::remove`.
    tx.db.execute(
        "UPDATE workspace SET removed_at = 0 WHERE id = ?1",
        [workspace],
    )?;
    for (table, key) in [
        ("item_version", "workspace, seq"),
        ("version_pin", "workspace, seq, why"),
        ("item_left", "workspace, item, root"),
        ("push", "workspace, account, id"),
        ("question", "workspace, id"),
        ("blob_use", "hash, workspace, root"),
        (
            "secret_box",
            "workspace, secret, version, recipient_kind, recipient",
        ),
        ("secret", "workspace, id, version"),
        ("private_doc", "account, workspace, kind, tag"),
        ("item", "workspace, id"),
    ] {
        let some = tx.db.execute(
            &format!(
                "DELETE FROM {table} WHERE ({key}) IN (
                     SELECT {key} FROM {table} WHERE workspace = ?1 LIMIT ?2)"
            ),
            params![workspace, ROWS],
        )?;
        if some > 0 {
            return Ok(false);
        }
    }
    tx.db.execute(
        "DELETE FROM role_grant WHERE scope IN ('workspace', 'root') AND place = ?1",
        [workspace],
    )?;
    tx.db
        .execute("DELETE FROM workspace WHERE id = ?1", [workspace])?;
    Ok(true)
}

fn forget_keys(tx: &Tx) -> Result<(), Trouble> {
    tx.db.execute(
        "DELETE FROM credential WHERE expires_at < ?1 OR revoked_at < ?1",
        [tx.now - DEAD_KEYS * DAY],
    )?;
    Ok(())
}

fn forget_lines(tx: &Tx, audit: i64) -> Result<usize, Trouble> {
    Ok(tx.db.execute(
        "DELETE FROM audit WHERE seq IN (SELECT seq FROM audit WHERE at < ?1 LIMIT ?2)",
        params![tx.now - audit * DAY, ROWS],
    )?)
}

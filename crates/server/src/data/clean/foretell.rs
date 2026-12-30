//! What the next cleanup would remove. Follows the rules of the cleanup itself, one table at a time.

use apivo_wire::WouldForget;
use rusqlite::Connection;

use crate::{clock::DAY, door::error::Trouble};

/// Workspaces deleted long enough ago (`?2`), then items the cleanup forgets: deleted before the
/// mark (`?1`), with no open question, and not the root of something that stays.
const LOST: &str = "WITH due AS (SELECT id FROM workspace WHERE removed_at < ?2),
     old AS (
         SELECT workspace, id, root FROM item i
         WHERE deleted = 1 AND seq <= ?1 AND workspace NOT IN (SELECT id FROM due)
           AND NOT EXISTS (SELECT 1 FROM question q WHERE q.workspace = i.workspace AND q.item = i.id
                           AND (q.settled_at IS NULL OR q.seq > ?1))),
     lost AS (
         SELECT workspace, id FROM old o WHERE root <> id OR NOT EXISTS (
             SELECT 1 FROM item c WHERE c.workspace = o.workspace AND c.root = o.id AND c.id <> o.id
               AND NOT EXISTS (SELECT 1 FROM old k WHERE k.workspace = c.workspace AND k.id = c.id)))";

/// What the next cleanup would remove if history were kept `days` days.
pub fn would_forget(db: &Connection, now: i64, days: i64) -> Result<WouldForget, Trouble> {
    // The next cleanup marks today first, so without an older mark it cuts at where things are now.
    let before: i64 = db.query_row(
        "SELECT ifnull((SELECT seq FROM day WHERE day >= ?1 ORDER BY day LIMIT 1),
                       (SELECT seq FROM meta))",
        [now / DAY - days],
        |row| row.get(0),
    )?;
    let count = |rest: &str| {
        let sql = format!("{LOST} SELECT count(*) FROM {rest}");
        db.query_row(&sql, [before, now - days * DAY], |row| row.get(0))
    };
    Ok(WouldForget {
        versions: count(
            "item_version v WHERE v.workspace NOT IN (SELECT id FROM due)
               AND (EXISTS (SELECT 1 FROM lost l WHERE l.workspace = v.workspace AND l.id = v.item)
                    OR (v.seq <= ?1 AND EXISTS (
                        SELECT 1 FROM item_version n WHERE n.workspace = v.workspace AND n.item = v.item
                          AND n.seq > v.seq AND n.seq <= ?1)))
               AND NOT EXISTS (
                   SELECT 1 FROM version_pin p WHERE p.workspace = v.workspace AND p.seq = v.seq)",
        )?,
        items: count("lost")?,
        workspaces: count("due")?,
    })
}

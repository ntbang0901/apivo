//! The sequence number shared by the whole server, and its epochs.
//!
//! Each start is a new epoch and the sequence number jumps a long way. That is the only way a
//! client notices the data was replaced with an older copy, so it must not be removed even though
//! it looks redundant.

use std::time::{Instant, SystemTime};

use rusqlite::{Connection, params};
use s1post_wire::Epoch;

use crate::{door::error::Trouble, random};

pub const JUMP: i64 = 1 << 32;

pub fn start(db: &Connection, now: i64) -> Result<(), Trouble> {
    db.execute_batch("SAVEPOINT epoch")?;
    let made = (|| -> Result<(), Trouble> {
        db.execute(
            "INSERT INTO epoch (number, id, seq, at)
             SELECT ifnull(max(number) + 1, 0), ?1, (SELECT seq FROM meta), ?2 FROM epoch",
            params![random::hex_id::<8>()?, now],
        )?;
        db.execute("UPDATE meta SET seq = seq + ?1", [JUMP])?;
        Ok(())
    })();
    db.execute_batch(if made.is_ok() {
        "RELEASE epoch"
    } else {
        "ROLLBACK TO epoch; RELEASE epoch"
    })?;
    made
}

pub fn current(db: &Connection) -> Result<String, Trouble> {
    let mut query = db.prepare_cached("SELECT id FROM epoch ORDER BY number DESC LIMIT 1")?;
    Ok(query.query_row([], |row| row.get(0))?)
}

pub fn chain(db: &Connection) -> Result<Vec<Epoch>, Trouble> {
    let mut query = db.prepare_cached("SELECT id, seq FROM epoch ORDER BY number")?;
    let rows = query.query_map([], |row| {
        Ok(Epoch {
            id: row.get(0)?,
            seq: row.get(1)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn seq(db: &Connection) -> Result<i64, Trouble> {
    let mut query = db.prepare_cached("SELECT seq FROM meta")?;
    Ok(query.query_row([], |row| row.get(0))?)
}

pub fn next(db: &Connection) -> Result<i64, Trouble> {
    let mut query = db.prepare_cached("UPDATE meta SET seq = seq + 1 RETURNING seq")?;
    Ok(query.query_row([], |row| row.get(0))?)
}

/// The wall clock drifted more than a minute from the monotonic clock.
pub fn jumped(before: (SystemTime, Instant), now: (SystemTime, Instant)) -> bool {
    let real = now.1.duration_since(before.1);
    let wall = now.0.duration_since(before.0);
    wall.map_or(true, |wall| wall.abs_diff(real).as_secs() > 60)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn only_a_clock_that_moved_on_its_own_counts_as_a_jump() {
        let before = (SystemTime::now(), Instant::now());
        let after = |wall: u64, real: u64| {
            (
                before.0 + Duration::from_secs(wall),
                before.1 + Duration::from_secs(real),
            )
        };
        assert!(!jumped(before, after(10, 10)));
        assert!(!jumped(before, after(60, 10)));
        assert!(jumped(before, after(3600, 10)));
        let back = (before.0 - Duration::from_secs(3600), before.1);
        assert!(jumped(before, back));
    }
}

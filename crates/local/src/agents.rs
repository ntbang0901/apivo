//! What AI agents may do here and what they did. Never stored in a workspace, so a file cannot grant
//! anything.

use openssl::sha::sha256;
use rusqlite::{OptionalExtension, Row, params};

use crate::{Db, DbError, Key, now};

/// Turns and their steps older than this are dropped.
pub const AGENT_LOG_KEPT: i64 = 30 * 24 * 60 * 60 * 1000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentConnection {
    pub workspace: String,
    pub name: String,
    pub program: String,
    pub access: String,
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentReach {
    pub secret: String,
    pub origin: String,
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentScript {
    pub hash: Vec<u8>,
    pub reviewed: bool,
    pub item: String,
    pub name: String,
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentTurn {
    pub id: i64,
    pub workspace: String,
    pub session: String,
    pub by: String,
    pub program: String,
    pub started_at: i64,
    pub last_at: i64,
    pub undone_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentStep {
    pub id: i64,
    pub turn: i64,
    pub at: i64,
    pub kind: String,
    pub item: String,
    pub name: String,
    pub detail: String,
    pub done: bool,
    pub state: String,
}

/// What names a script: the same text is the same script wherever it sits.
pub fn script_hash(source: &str) -> Vec<u8> {
    sha256(source.trim().as_bytes()).to_vec()
}

const TURN: &str = "id, workspace, session, by, program, started_at, last_at, undone_at";

fn turn(row: &Row<'_>) -> rusqlite::Result<AgentTurn> {
    Ok(AgentTurn {
        id: row.get(0)?,
        workspace: row.get(1)?,
        session: row.get(2)?,
        by: row.get(3)?,
        program: row.get(4)?,
        started_at: row.get(5)?,
        last_at: row.get(6)?,
        undone_at: row.get(7)?,
    })
}

fn place(turn: i64) -> String {
    format!("agent-step/{turn}")
}

impl Db {
    pub fn agent_connection(
        &self,
        workspace: &str,
        name: &str,
    ) -> Result<Option<AgentConnection>, DbError> {
        let all = self.agent_connections()?;
        let found = all
            .into_iter()
            .find(|one| one.workspace == workspace && one.name == name);
        Ok(found)
    }

    pub fn agent_connections(&self) -> Result<Vec<AgentConnection>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT workspace, name, program, access, at FROM agent_connection ORDER BY at DESC",
        )?;
        let rows = query.query_map([], |row| {
            Ok(AgentConnection {
                workspace: row.get(0)?,
                name: row.get(1)?,
                program: row.get(2)?,
                access: row.get(3)?,
                at: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn set_agent_connection(
        &self,
        workspace: &str,
        name: &str,
        program: &str,
        access: &str,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT OR REPLACE INTO agent_connection (workspace, name, program, access, at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![workspace, name, program, access, now()],
        )?;
        Ok(())
    }

    pub fn remove_agent_connection(&self, workspace: &str, name: &str) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM agent_connection WHERE workspace = ?1 AND name = ?2",
            params![workspace, name],
        )?;
        Ok(())
    }

    pub fn agent_reaches(&self, workspace: &str) -> Result<Vec<AgentReach>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT secret, origin, at FROM agent_reach WHERE workspace = ?1 ORDER BY origin, secret",
        )?;
        let rows = query.query_map([workspace], |row| {
            Ok(AgentReach {
                secret: row.get(0)?,
                origin: row.get(1)?,
                at: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn add_agent_reach(
        &self,
        workspace: &str,
        secret: &str,
        origin: &str,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT OR IGNORE INTO agent_reach (workspace, secret, origin, at) VALUES (?1, ?2, ?3, ?4)",
            params![workspace, secret, origin, now()],
        )?;
        Ok(())
    }

    pub fn remove_agent_reach(
        &self,
        workspace: &str,
        secret: &str,
        origin: &str,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM agent_reach WHERE workspace = ?1 AND secret = ?2 AND origin = ?3",
            params![workspace, secret, origin],
        )?;
        Ok(())
    }

    pub fn agent_scripts(&self, workspace: &str) -> Result<Vec<AgentScript>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT hash, reviewed, item, name, at FROM agent_script WHERE workspace = ?1
             ORDER BY reviewed, at DESC",
        )?;
        let rows = query.query_map([workspace], |row| {
            Ok(AgentScript {
                hash: row.get(0)?,
                reviewed: row.get(1)?,
                item: row.get(2)?,
                name: row.get(3)?,
                at: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// `overwrite` false keeps what is already recorded: sending must not approve a script an agent
    /// wrote.
    pub fn record_agent_script(
        &self,
        workspace: &str,
        source: &str,
        reviewed: bool,
        item: &str,
        name: &str,
        overwrite: bool,
    ) -> Result<(), DbError> {
        let conflict = if overwrite { "REPLACE" } else { "IGNORE" };
        self.lock().execute(
            &format!(
                "INSERT OR {conflict} INTO agent_script (workspace, hash, reviewed, item, name, at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
            ),
            params![workspace, script_hash(source), reviewed, item, name, now()],
        )?;
        Ok(())
    }

    pub fn review_agent_script(
        &self,
        workspace: &str,
        hash: &[u8],
        reviewed: bool,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE agent_script SET reviewed = ?3, at = ?4 WHERE workspace = ?1 AND hash = ?2",
            params![workspace, hash, reviewed, now()],
        )?;
        Ok(())
    }

    /// The running turn of this session, or a new one after `idle` milliseconds of quiet.
    pub fn agent_turn_for(
        &self,
        workspace: &str,
        session: &str,
        by: &str,
        program: &str,
        idle: i64,
    ) -> Result<i64, DbError> {
        let at = now();
        let connection = self.lock();
        let found: Option<i64> = connection
            .query_row(
                "SELECT id FROM agent_turn WHERE workspace = ?1 AND session = ?2 AND undone_at IS NULL
                 AND last_at >= ?3 ORDER BY id DESC LIMIT 1",
                params![workspace, session, at - idle],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(id) = found {
            connection.execute(
                "UPDATE agent_turn SET last_at = ?2 WHERE id = ?1",
                params![id, at],
            )?;
            return Ok(id);
        }
        connection.execute(
            "DELETE FROM agent_turn WHERE last_at < ?1",
            params![at - AGENT_LOG_KEPT],
        )?;
        connection.execute(
            "INSERT INTO agent_turn (workspace, session, by, program, started_at, last_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![workspace, session, by, program, at],
        )?;
        Ok(connection.last_insert_rowid())
    }

    /// Turns that changed or sent something, newest first.
    pub fn agent_turns(&self, workspace: &str, limit: u32) -> Result<Vec<AgentTurn>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {TURN} FROM agent_turn WHERE workspace = ?1
             AND EXISTS (SELECT 1 FROM agent_step WHERE turn = agent_turn.id)
             ORDER BY id DESC LIMIT ?2"
        ))?;
        let rows = query.query_map(params![workspace, limit], turn)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn agent_turn(&self, workspace: &str, id: i64) -> Result<Option<AgentTurn>, DbError> {
        let connection = self.lock();
        let found = connection
            .query_row(
                &format!("SELECT {TURN} FROM agent_turn WHERE workspace = ?1 AND id = ?2"),
                params![workspace, id],
                turn,
            )
            .optional()?;
        Ok(found)
    }

    pub fn set_agent_turn_undone(&self, id: i64, at: Option<i64>) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE agent_turn SET undone_at = ?2 WHERE id = ?1",
            params![id, at],
        )?;
        Ok(())
    }

    /// Records a step before it is carried out. `detail` is kept encrypted: it holds content and
    /// values from before the change.
    pub fn add_agent_step(
        &self,
        key: &Key,
        turn: i64,
        kind: &str,
        item: &str,
        name: &str,
        detail: &str,
    ) -> Result<i64, DbError> {
        let sealed = key.seal(&place(turn), detail)?;
        let connection = self.lock();
        connection.execute(
            "INSERT INTO agent_step (turn, at, kind, item, name, sealed) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![turn, now(), kind, item, name, sealed],
        )?;
        Ok(connection.last_insert_rowid())
    }

    /// Marks a step carried out, with what the change turned out to be.
    pub fn finish_agent_step(
        &self,
        key: &Key,
        turn: i64,
        id: i64,
        item: &str,
        detail: &str,
    ) -> Result<(), DbError> {
        let sealed = key.seal(&place(turn), detail)?;
        self.lock().execute(
            "UPDATE agent_step SET done = 1, item = ?2, sealed = ?3 WHERE id = ?1",
            params![id, item, sealed],
        )?;
        Ok(())
    }

    pub fn drop_agent_step(&self, id: i64) -> Result<(), DbError> {
        self.lock()
            .execute("DELETE FROM agent_step WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn set_agent_step_state(&self, id: i64, state: &str) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE agent_step SET state = ?2 WHERE id = ?1",
            params![id, state],
        )?;
        Ok(())
    }

    /// Steps of one turn, oldest first.
    pub fn agent_steps(&self, key: &Key, turn: i64) -> Result<Vec<AgentStep>, DbError> {
        self.steps(key, turn, "sealed")
    }

    /// As [`Db::agent_steps`], with `detail` only on what was sent. The rest holds whole items, too
    /// much to open for a list read again on every change.
    pub fn agent_steps_listed(&self, key: &Key, turn: i64) -> Result<Vec<AgentStep>, DbError> {
        self.steps(key, turn, "CASE kind WHEN 'send' THEN sealed END")
    }

    fn steps(&self, key: &Key, turn: i64, sealed: &str) -> Result<Vec<AgentStep>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT id, turn, at, kind, item, name, {sealed}, done, state FROM agent_step
             WHERE turn = ?1 ORDER BY id",
        ))?;
        let rows = query.query_map([turn], |row| {
            let sealed: Option<Vec<u8>> = row.get(6)?;
            let step = AgentStep {
                id: row.get(0)?,
                turn: row.get(1)?,
                at: row.get(2)?,
                kind: row.get(3)?,
                item: row.get(4)?,
                name: row.get(5)?,
                detail: String::new(),
                done: row.get(7)?,
                state: row.get(8)?,
            };
            Ok((step, sealed))
        })?;
        rows.map(|row| {
            let (mut step, sealed) = row?;
            if let Some(sealed) = sealed {
                step.detail = key.open(&place(turn), &sealed)?;
            }
            Ok(step)
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_session_starts_a_new_turn_and_steps_stay_sealed() {
        let db = Db::in_memory().unwrap();
        let key = db.key().unwrap().clone();
        let turn = db
            .agent_turn_for("w", "s", "Agent", "/bin/a", 60_000)
            .unwrap();
        assert_eq!(
            db.agent_turn_for("w", "s", "Agent", "/bin/a", 60_000)
                .unwrap(),
            turn
        );
        assert_ne!(
            db.agent_turn_for("w", "s", "Agent", "/bin/a", -1).unwrap(),
            turn
        );
        let step = db
            .add_agent_step(&key, turn, "edit", "a", "Đơn", "secret-before")
            .unwrap();
        db.finish_agent_step(&key, turn, step, "a", "secret-before-after")
            .unwrap();
        let steps = db.agent_steps(&key, turn).unwrap();
        assert_eq!(
            (steps[0].done, &*steps[0].detail),
            (true, "secret-before-after")
        );
        assert_eq!(db.agent_turns("w", 10).unwrap().len(), 1);
        db.add_agent_step(&key, turn, "send", "a", "Đơn", "GET /")
            .unwrap();
        let listed = db.agent_steps_listed(&key, turn).unwrap();
        let details: Vec<_> = listed.iter().map(|step| &*step.detail).collect();
        assert_eq!(details, ["", "GET /"]);
    }

    #[test]
    fn sending_does_not_approve_what_an_agent_wrote() {
        let db = Db::in_memory().unwrap();
        db.record_agent_script("w", "a()", false, "i", "Đơn", true)
            .unwrap();
        db.record_agent_script("w", "a()\n", true, "i", "Đơn", false)
            .unwrap();
        assert!(!db.agent_scripts("w").unwrap()[0].reviewed);
        db.review_agent_script("w", &script_hash("a()"), true)
            .unwrap();
        assert!(db.agent_scripts("w").unwrap()[0].reviewed);
    }
}

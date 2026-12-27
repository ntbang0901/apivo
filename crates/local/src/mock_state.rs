//! `pm.state` của mock viết bằng code.

use rusqlite::{OptionalExtension, params};

use crate::{
    Db, DbError,
    runs::{pack, unpack},
};

/// Một giá trị đang giữ: phiên, khóa và JSON.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MockStateRow {
    pub session: String,
    pub key: String,
    pub value: String,
}

impl Db {
    pub fn mock_state(&self, workspace: &str, mock: &str) -> Result<Vec<MockStateRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT session, key, value FROM mock_state
             WHERE workspace = ?1 AND mock = ?2 ORDER BY session, key",
        )?;
        let rows = query.query_map([workspace, mock], |row| {
            Ok(MockStateRow {
                session: row.get(0)?,
                key: row.get(1)?,
                value: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Thay toàn bộ state đang giữ của một mock.
    pub fn set_mock_state(
        &self,
        workspace: &str,
        mock: &str,
        rows: &[MockStateRow],
    ) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        change.execute(
            "DELETE FROM mock_state WHERE workspace = ?1 AND mock = ?2",
            [workspace, mock],
        )?;
        {
            let mut insert = change.prepare_cached(
                "INSERT OR REPLACE INTO mock_state (workspace, mock, session, key, value)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for row in rows {
                insert.execute(params![workspace, mock, row.session, row.key, row.value])?;
            }
        }
        change.commit()?;
        Ok(())
    }

    /// Ghi state lúc một lần chạy kết thúc.
    pub fn keep_mock_run_state(&self, run: i64, state: &[u8]) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE mock_run SET kept_state = ?2 WHERE id = ?1",
            params![run, pack(state)],
        )?;
        Ok(())
    }

    pub fn mock_run_state(&self, workspace: &str, run: i64) -> Result<Option<Vec<u8>>, DbError> {
        let found: Option<Option<Vec<u8>>> = self
            .lock()
            .prepare_cached("SELECT kept_state FROM mock_run WHERE id = ?1 AND workspace = ?2")?
            .query_row(params![run, workspace], |row| row.get(0))
            .optional()?;
        found.flatten().as_deref().map(unpack).transpose()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Db, MockStateRow, NewMockRun};

    #[test]
    fn state_is_replaced_per_mock_and_a_run_keeps_its_own_copy() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("s1post.db")).unwrap();
        let row = |session: &str, key: &str| MockStateRow {
            session: session.into(),
            key: key.into(),
            value: "1".into(),
        };
        db.set_mock_state("w", "a", &[row("", "n"), row("x", "n")])
            .unwrap();
        db.set_mock_state("w", "b", &[row("", "m")]).unwrap();
        db.set_mock_state("w", "a", &[row("x", "k")]).unwrap();
        assert_eq!(db.mock_state("w", "a").unwrap(), [row("x", "k")]);
        assert_eq!(db.mock_state("w", "b").unwrap(), [row("", "m")]);

        let run = db.start_mock_run("w", &NewMockRun::default()).unwrap();
        assert_eq!(db.mock_run_state("w", run).unwrap(), None);
        db.keep_mock_run_state(run, b"{}").unwrap();
        assert_eq!(db.mock_run_state("w", run).unwrap(), Some(b"{}".to_vec()));
        assert_eq!(db.mock_run_state("khác", run).unwrap(), None);
    }
}

use rusqlite::params;

use crate::{Db, DbError, now, vault::grants::hash};

/// Một nơi có script được đọc cookie của một máy mà không phải hỏi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CookieGrant {
    /// ID collection, hoặc ID của request không nằm trong collection nào.
    pub owner: String,
    /// Tên lúc đồng ý.
    pub name: String,
    pub host: String,
    pub at: i64,
}

impl Db {
    /// Mới đồng ý đứng trước.
    pub fn cookie_grants(&self, workspace: &str) -> Result<Vec<CookieGrant>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT owner, name, host, at FROM cookie_grant WHERE workspace = ?1
             ORDER BY at DESC, name, host",
        )?;
        let rows = query.query_map([workspace], |row| {
            Ok(CookieGrant {
                owner: row.get(0)?,
                name: row.get(1)?,
                host: row.get(2)?,
                at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn has_cookie_grant(&self, workspace: &str, owner: &str) -> Result<bool, DbError> {
        Ok(self
            .lock()
            .prepare_cached("SELECT 1 FROM cookie_grant WHERE workspace = ?1 AND owner = ?2")?
            .exists([workspace, owner])?)
    }

    /// Đúng khi máy đó đã được cho phép và script này đã có lúc đồng ý hoặc do chính người dùng sửa.
    pub fn allows_cookies(
        &self,
        workspace: &str,
        owner: &str,
        host: &str,
        script: &str,
    ) -> Result<bool, DbError> {
        Ok(self
            .lock()
            .prepare_cached(
                "SELECT 1 FROM cookie_grant_script
                 WHERE workspace = ?1 AND owner = ?2 AND host = ?3 AND script = ?4",
            )?
            .exists([workspace, owner, host, &hash(script)])?)
    }

    /// Script này đã được cho phép đọc cookie của ít nhất một máy.
    pub fn knows_cookie_script(
        &self,
        workspace: &str,
        owner: &str,
        script: &str,
    ) -> Result<bool, DbError> {
        Ok(self
            .lock()
            .prepare_cached(
                "SELECT 1 FROM cookie_grant_script
                 WHERE workspace = ?1 AND owner = ?2 AND script = ?3",
            )?
            .exists([workspace, owner, &hash(script)])?)
    }

    /// Đồng ý cho một máy, kèm những script đang có.
    pub fn grant_cookies(
        &self,
        workspace: &str,
        owner: &str,
        name: &str,
        host: &str,
        scripts: &[String],
    ) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        change.execute(
            "INSERT INTO cookie_grant (workspace, owner, host, name, at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT DO UPDATE SET name = ?4, at = ?5",
            params![workspace, owner, host, name, now()],
        )?;
        for script in scripts {
            change.execute(
                "INSERT INTO cookie_grant_script (workspace, owner, host, script)
                 VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
                [workspace, owner, host, &hash(script)],
            )?;
        }
        change.commit()?;
        Ok(())
    }

    /// Chính người dùng vừa sửa script trong app: bản mới đọc được đúng những máy mà bản cũ đọc được.
    /// Không có bản cũ thì là script họ vừa thêm vào nơi đã đồng ý.
    pub fn learn_cookie_script(
        &self,
        workspace: &str,
        owner: &str,
        old: Option<&str>,
        new: &str,
    ) -> Result<(), DbError> {
        let old = old.map(hash);
        self.lock().execute(
            "INSERT INTO cookie_grant_script (workspace, owner, host, script)
             SELECT workspace, owner, host, ?4 FROM cookie_grant g
             WHERE workspace = ?1 AND owner = ?2 AND (?3 IS NULL OR EXISTS (
                 SELECT 1 FROM cookie_grant_script s
                 WHERE s.workspace = g.workspace AND s.owner = g.owner AND s.host = g.host
                 AND s.script = ?3))
             ON CONFLICT DO NOTHING",
            params![workspace, owner, old, hash(new)],
        )?;
        Ok(())
    }

    pub fn revoke_cookies(&self, workspace: &str, owner: &str, host: &str) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        for sql in [
            "DELETE FROM cookie_grant WHERE workspace = ?1 AND owner = ?2 AND host = ?3",
            "DELETE FROM cookie_grant_script WHERE workspace = ?1 AND owner = ?2 AND host = ?3",
        ] {
            change.execute(sql, [workspace, owner, host])?;
        }
        change.commit()?;
        Ok(())
    }
}

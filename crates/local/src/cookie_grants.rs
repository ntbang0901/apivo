use rusqlite::{Connection, params};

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
                "SELECT 1 FROM cookie_grant g JOIN cookie_grant_script s
                 USING (workspace, owner)
                 WHERE g.workspace = ?1 AND g.owner = ?2 AND g.host = ?3 AND s.script = ?4",
            )?
            .exists([workspace, owner, host, &hash(script)])?)
    }

    pub fn allows_cookie_script(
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
            learn(&change, workspace, owner, script)?;
        }
        change.commit()?;
        Ok(())
    }

    /// Thêm một script vào nơi đã được đồng ý, khi chính người dùng vừa sửa nó trong app.
    pub fn learn_cookie_script(
        &self,
        workspace: &str,
        owner: &str,
        script: &str,
    ) -> Result<(), DbError> {
        learn(&self.lock(), workspace, owner, script)
    }

    pub fn revoke_cookies(&self, workspace: &str, owner: &str, host: &str) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        change.execute(
            "DELETE FROM cookie_grant WHERE workspace = ?1 AND owner = ?2 AND host = ?3",
            [workspace, owner, host],
        )?;
        // Không còn máy nào thì lần đồng ý sau bắt đầu lại, không mang theo script cũ.
        change.execute(
            "DELETE FROM cookie_grant_script WHERE workspace = ?1 AND owner = ?2
             AND NOT EXISTS (SELECT 1 FROM cookie_grant WHERE workspace = ?1 AND owner = ?2)",
            [workspace, owner],
        )?;
        change.commit()?;
        Ok(())
    }
}

fn learn(
    connection: &Connection,
    workspace: &str,
    owner: &str,
    script: &str,
) -> Result<(), DbError> {
    connection.execute(
        "INSERT INTO cookie_grant_script (workspace, owner, script) VALUES (?1, ?2, ?3)
         ON CONFLICT DO NOTHING",
        [workspace, owner, &hash(script)],
    )?;
    Ok(())
}

//! Những server máy này biết, và phiên đăng nhập của chúng. Khóa phiên chỉ nằm ở dạng mã hóa.

use rusqlite::{OptionalExtension, params};

use crate::{Db, DbError, Key, now};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteRow {
    /// Mã riêng của server.
    pub id: String,
    pub address: String,
    /// SHA-256 của chứng chỉ. `None` là chứng chỉ được hệ điều hành tin.
    pub pin: Option<Vec<u8>>,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionRow {
    pub remote: String,
    pub account: String,
    /// `app` hay `cli`: mỗi chương trình một phiên, để đăng xuất nơi này không đá nơi kia.
    pub client: String,
    pub login: String,
    pub name: String,
    pub at: i64,
}

fn place(remote: &str, account: &str) -> String {
    format!("remote/{remote}/{account}")
}

impl Db {
    pub fn save_remote(&self, remote: &RemoteRow) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT INTO remote (id, address, pin, name, added_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (id) DO UPDATE SET address = ?2, pin = ?3, name = ?4",
            params![remote.id, remote.address, remote.pin, remote.name, now()],
        )?;
        Ok(())
    }

    /// Theo thứ tự thêm vào.
    pub fn remotes(&self) -> Result<Vec<RemoteRow>, DbError> {
        let connection = self.lock();
        let mut query = connection
            .prepare_cached("SELECT id, address, pin, name FROM remote ORDER BY added_at, id")?;
        let rows = query.query_map([], |row| {
            Ok(RemoteRow {
                id: row.get(0)?,
                address: row.get(1)?,
                pin: row.get(2)?,
                name: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Bỏ server và mọi phiên của nó.
    pub fn remove_remote(&self, id: &str) -> Result<(), DbError> {
        self.lock()
            .execute("DELETE FROM remote WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn save_session(
        &self,
        key: &Key,
        session: &SessionRow,
        token: &str,
    ) -> Result<(), DbError> {
        let sealed = key.seal(&place(&session.remote, &session.account), token)?;
        self.lock().execute(
            "INSERT OR REPLACE INTO remote_session (remote, account, client, login, name, sealed, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                session.remote,
                session.account,
                session.client,
                session.login,
                session.name,
                sealed,
                session.at
            ],
        )?;
        Ok(())
    }

    /// Phiên của chương trình này ở mọi server.
    pub fn sessions(&self, client: &str) -> Result<Vec<SessionRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT remote, account, client, login, name, at FROM remote_session
             WHERE client = ?1 ORDER BY at DESC",
        )?;
        let rows = query.query_map([client], |row| {
            Ok(SessionRow {
                remote: row.get(0)?,
                account: row.get(1)?,
                client: row.get(2)?,
                login: row.get(3)?,
                name: row.get(4)?,
                at: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn session_token(
        &self,
        key: &Key,
        remote: &str,
        account: &str,
        client: &str,
    ) -> Result<Option<String>, DbError> {
        let sealed: Option<Vec<u8>> = self
            .lock()
            .prepare_cached(
                "SELECT sealed FROM remote_session WHERE remote = ?1 AND account = ?2 AND client = ?3",
            )?
            .query_row([remote, account, client], |row| row.get(0))
            .optional()?;
        sealed
            .map(|sealed| key.open(&place(remote, account), &sealed))
            .transpose()
    }

    pub fn remove_session(&self, remote: &str, account: &str, client: &str) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM remote_session WHERE remote = ?1 AND account = ?2 AND client = ?3",
            [remote, account, client],
        )?;
        Ok(())
    }
}

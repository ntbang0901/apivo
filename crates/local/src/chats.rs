//! Conversations with an agent. Kept here only: never in a workspace, never synced.

use rusqlite::{OptionalExtension, Row, params};

use crate::{Db, DbError, now};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chat {
    pub id: String,
    pub workspace: String,
    pub agent: String,
    pub title: String,
    pub session: String,
    pub resumable: bool,
    pub folder: String,
    pub updated_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatLine {
    pub seq: i64,
    pub rev: i64,
    pub body: String,
}

const CHAT: &str = "id, workspace, agent, title, session, resumable, folder, updated_at";

fn chat(row: &Row<'_>) -> rusqlite::Result<Chat> {
    Ok(Chat {
        id: row.get(0)?,
        workspace: row.get(1)?,
        agent: row.get(2)?,
        title: row.get(3)?,
        session: row.get(4)?,
        resumable: row.get(5)?,
        folder: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

impl Db {
    pub fn add_chat(&self, one: &Chat) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT INTO agent_chat (id, workspace, agent, title, session, resumable, folder, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                one.id,
                one.workspace,
                one.agent,
                one.title,
                one.session,
                one.resumable,
                one.folder,
                one.updated_at
            ],
        )?;
        Ok(())
    }

    /// Something was said just now. `title` names a chat that has no name yet.
    pub fn touch_chat(&self, id: &str, title: &str) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE agent_chat SET updated_at = ?2, title = IIF(title = '', ?3, title) WHERE id = ?1",
            params![id, now(), title],
        )?;
        Ok(())
    }

    /// The agent's own id of the conversation, and whether it can open that again.
    pub fn set_chat_session(
        &self,
        id: &str,
        session: &str,
        resumable: bool,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE agent_chat SET session = ?2, resumable = ?3 WHERE id = ?1",
            params![id, session, resumable],
        )?;
        Ok(())
    }

    pub fn set_chat_folder(&self, id: &str, folder: &str) -> Result<(), DbError> {
        self.lock().execute(
            "UPDATE agent_chat SET folder = ?2 WHERE id = ?1",
            params![id, folder],
        )?;
        Ok(())
    }

    pub fn chat(&self, workspace: &str, id: &str) -> Result<Option<Chat>, DbError> {
        let found = self
            .lock()
            .query_row(
                &format!(
                    "SELECT {CHAT} FROM agent_chat
                     WHERE workspace = ?1 AND id = ?2 AND removed_at IS NULL"
                ),
                params![workspace, id],
                chat,
            )
            .optional()?;
        Ok(found)
    }

    /// Newest first. A chat nothing was said in is not listed.
    pub fn chats(&self, workspace: &str) -> Result<Vec<Chat>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(&format!(
            "SELECT {CHAT} FROM agent_chat WHERE workspace = ?1 AND removed_at IS NULL
             AND EXISTS (SELECT 1 FROM agent_message WHERE chat = agent_chat.id)
             ORDER BY updated_at DESC, id"
        ))?;
        let rows = query.query_map([workspace], chat)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn rename_chat(&self, workspace: &str, id: &str, title: &str) -> Result<bool, DbError> {
        let changed = self.lock().execute(
            "UPDATE agent_chat SET title = ?3 WHERE workspace = ?1 AND id = ?2",
            params![workspace, id, title],
        )?;
        Ok(changed > 0)
    }

    /// Sets a chat aside, or brings it back.
    pub fn set_chat_removed(
        &self,
        workspace: &str,
        id: &str,
        removed: bool,
    ) -> Result<bool, DbError> {
        let at = removed.then(now);
        let changed = self.lock().execute(
            "UPDATE agent_chat SET removed_at = ?3 WHERE workspace = ?1 AND id = ?2",
            params![workspace, id, at],
        )?;
        Ok(changed > 0)
    }

    /// Drops chats not touched since `before`, those set aside before `removed_before`, and those nothing
    /// was said in.
    pub fn purge_chats(&self, before: i64, removed_before: i64) -> Result<(), DbError> {
        self.lock().execute(
            "DELETE FROM agent_chat WHERE updated_at < ?1 OR removed_at < ?2
             OR NOT EXISTS (SELECT 1 FROM agent_message WHERE chat = agent_chat.id)",
            params![before, removed_before],
        )?;
        Ok(())
    }

    pub fn put_chat_line(&self, chat: &str, line: &ChatLine) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT OR REPLACE INTO agent_message (chat, seq, rev, body) VALUES (?1, ?2, ?3, ?4)",
            params![chat, line.seq, line.rev, line.body],
        )?;
        Ok(())
    }

    /// The lines changed after `rev`, in the order of the conversation.
    pub fn chat_lines(&self, chat: &str, rev: i64) -> Result<Vec<ChatLine>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT seq, rev, body FROM agent_message WHERE chat = ?1 AND rev > ?2 ORDER BY seq",
        )?;
        let rows = query.query_map(params![chat, rev], |row| {
            Ok(ChatLine {
                seq: row.get(0)?,
                rev: row.get(1)?,
                body: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The last `seq` and `rev` used in a chat, 0 when empty.
    pub fn chat_end(&self, chat: &str) -> Result<(i64, i64), DbError> {
        let end = self.lock().query_row(
            "SELECT IFNULL(MAX(seq), 0), IFNULL(MAX(rev), 0) FROM agent_message WHERE chat = ?1",
            [chat],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok(end)
    }
}

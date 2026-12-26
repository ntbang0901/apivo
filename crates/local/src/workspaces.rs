use rusqlite::{Connection, Row, params};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::{Db, DbError, now};

/// Một workspace đã từng mở trên máy này.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceRow {
    /// Khóa của mọi dữ liệu trên máy này. Thường trùng với `manifest`.
    pub id: String,
    /// ID ghi trong file `s1post.yaml`.
    pub manifest: String,
    pub path: String,
    pub name: String,
    pub opened_at: i64,
    pub starred: bool,
    pub archived_at: Option<i64>,
    /// `false` khi người dùng đã bỏ nó khỏi danh sách.
    pub listed: bool,
    /// Màu chỉ dùng trên máy này.
    pub look: Option<Value>,
}

/// Những gì máy này giữ cho một workspace mà thư mục của nó không có.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
pub struct LocalData {
    pub secrets: u32,
    pub drafts: u32,
    pub history: u32,
    pub trash: u32,
}

/// Bí mật của workspace nằm dưới tên chủ dạng `values/<workspace>/<nơi giữ biến>`.
const OWNED: &str = "instr(owner || '/', '/' || ?1 || '/') > 0";
/// Hỏi chính cơ sở dữ liệu, để bảng thêm sau này không bị quên khi xóa workspace.
const TABLES_BY_WORKSPACE: &str = "SELECT t.name FROM sqlite_master t, pragma_table_info(t.name) c
    WHERE t.type = 'table' AND t.sql NOT LIKE 'CREATE VIRTUAL%' AND c.name = 'workspace'";

impl Db {
    pub fn remember_workspace(
        &self,
        id: &str,
        manifest: &str,
        path: &str,
        name: &str,
    ) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT INTO workspace (id, manifest, path, name, opened_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (id) DO UPDATE SET manifest = ?2, path = ?3, name = ?4, opened_at = ?5,
             listed = 1",
            params![id, manifest, path, name, now()],
        )?;
        Ok(())
    }

    /// Mới mở đứng trước, kể cả những cái đã lưu trữ hoặc đã bỏ khỏi danh sách.
    pub fn workspaces(&self) -> Result<Vec<WorkspaceRow>, DbError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT id, manifest, path, name, opened_at, starred, archived_at, listed, look
             FROM workspace ORDER BY opened_at DESC, rowid DESC",
        )?;
        let rows = query.query_map([], read)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn workspace(&self, id: &str) -> Result<Option<WorkspaceRow>, DbError> {
        Ok(self.workspaces()?.into_iter().find(|row| row.id == id))
    }

    pub fn rename_workspace(&self, id: &str, name: &str) -> Result<(), DbError> {
        self.change(
            "UPDATE workspace SET name = ?2 WHERE id = ?1",
            params![id, name],
        )
    }

    pub fn place_workspace(&self, id: &str, path: &str) -> Result<(), DbError> {
        self.change(
            "UPDATE workspace SET path = ?2 WHERE id = ?1",
            params![id, path],
        )
    }

    pub fn star_workspace(&self, id: &str, starred: bool) -> Result<(), DbError> {
        self.change(
            "UPDATE workspace SET starred = ?2 WHERE id = ?1",
            params![id, starred],
        )
    }

    /// Lưu trữ chỉ là ẩn khỏi các danh sách. File và dữ liệu trên máy còn nguyên.
    pub fn archive_workspace(&self, id: &str, archived: bool) -> Result<(), DbError> {
        self.change(
            "UPDATE workspace SET archived_at = ?2 WHERE id = ?1",
            params![id, archived.then(now)],
        )
    }

    pub fn paint_workspace(&self, id: &str, look: Option<&Value>) -> Result<(), DbError> {
        self.change(
            "UPDATE workspace SET look = ?2 WHERE id = ?1",
            params![id, look.map(Value::to_string)],
        )
    }

    /// Bỏ khỏi danh sách đã mở. Thư mục của người dùng và dữ liệu trên máy không bị đụng tới, nên mở
    /// lại là thấy như cũ.
    pub fn list_workspace(&self, id: &str, listed: bool) -> Result<(), DbError> {
        self.change(
            "UPDATE workspace SET listed = ?2 WHERE id = ?1",
            params![id, listed],
        )
    }

    pub fn local_data(&self, id: &str) -> Result<LocalData, DbError> {
        let connection = self.lock();
        let count = |table: &str, filter: &str| {
            let query = format!("SELECT count(*) FROM {table} WHERE {filter}");
            connection.query_row(&query, [id], |row| row.get(0))
        };
        Ok(LocalData {
            secrets: count("secret", OWNED)?,
            drafts: count("draft", "workspace = ?1")?,
            history: count("history", "workspace = ?1")?,
            trash: count("trash", "workspace = ?1")?,
        })
    }

    /// Xóa hẳn mọi thứ máy này giữ cho workspace, kể cả giá trị bí mật.
    pub fn erase_workspace(&self, id: &str) -> Result<(), DbError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        erase(&change, id)?;
        change.commit()?;
        Ok(())
    }

    fn change(&self, query: &str, values: impl rusqlite::Params) -> Result<(), DbError> {
        self.lock().execute(query, values)?;
        Ok(())
    }
}

fn erase(connection: &Connection, id: &str) -> Result<(), DbError> {
    let tables: Vec<String> = connection
        .prepare(TABLES_BY_WORKSPACE)?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    for table in tables {
        connection.execute(&format!("DELETE FROM {table} WHERE workspace = ?1"), [id])?;
    }
    connection.execute(&format!("DELETE FROM secret WHERE {OWNED}"), [id])?;
    connection.execute("DELETE FROM workspace WHERE id = ?1", [id])?;
    Ok(())
}

fn read(row: &Row<'_>) -> rusqlite::Result<WorkspaceRow> {
    let id: String = row.get(0)?;
    let manifest: String = row.get(1)?;
    let look: Option<String> = row.get(8)?;
    Ok(WorkspaceRow {
        manifest: if manifest.is_empty() {
            id.clone()
        } else {
            manifest
        },
        id,
        path: row.get(2)?,
        name: row.get(3)?,
        opened_at: row.get(4)?,
        starred: row.get(5)?,
        archived_at: row.get(6)?,
        listed: row.get(7)?,
        // Màu hỏng thì coi như chưa chọn màu, còn hơn không hiện được danh sách.
        look: look.and_then(|text| serde_json::from_str(&text).ok()),
    })
}

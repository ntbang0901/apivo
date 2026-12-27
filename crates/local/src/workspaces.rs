use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::{Db, DbError, Key, now, secrets::place, tokens};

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

/// Những dòng đổi chủ khi một phần của workspace này sang workspace kia.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Handover {
    pub history: Vec<i64>,
    /// Không gồm lần chạy của monitor.
    pub runs: Vec<i64>,
    /// ID monitor đi theo, cùng kết quả và lần chạy của nó.
    pub monitors: Vec<String>,
    /// ID nháp đi theo; `Some` thì đặt luôn `parent` của nháp thành giá trị đó.
    pub drafts: Vec<(String, Option<Value>)>,
    /// Token đã đăng nhập, cái nên được dùng trước đứng trước.
    pub tokens: Vec<String>,
    pub environments: Vec<String>,
    /// Tên chủ cũ và mới của những giá trị bí mật.
    pub owners: Vec<(String, String)>,
    /// ID cũ và mới của những mock: các lần chạy và `pm.state` đi theo.
    pub mocks: Vec<(String, String)>,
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

    /// Những lần gửi còn trong lịch sử.
    pub fn history_ids(&self, workspace: &str) -> Result<Vec<i64>, DbError> {
        self.visible_ids("history WHERE removed_at IS NULL", workspace)
    }

    /// Những lần chạy còn trong danh sách. Lần chạy của monitor chỉ đi cùng monitor.
    pub fn run_ids(&self, workspace: &str) -> Result<Vec<i64>, DbError> {
        self.visible_ids(
            "run WHERE monitor IS NULL AND removed_at IS NULL",
            workspace,
        )
    }

    fn visible_ids(&self, rows: &str, workspace: &str) -> Result<Vec<i64>, DbError> {
        let connection = self.lock();
        let query = format!("SELECT id FROM {rows} AND workspace = ?1 ORDER BY id");
        let mut query = connection.prepare(&query)?;
        let rows = query.query_map([workspace], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Đổi chủ trong một giao dịch: hỏng ở đâu thì không dòng nào đổi. Gọi lại với `from` và `to`
    /// đảo chỗ để trả về.
    pub fn hand_over(&self, from: &str, to: &str, what: &Handover) -> Result<(), DbError> {
        let mut sealed = !what.tokens.is_empty();
        for (owner, _) in &what.owners {
            sealed |= !self.secrets(owner)?.is_empty();
        }
        // Lấy khóa trước khi giữ kết nối, vì hệ điều hành có thể đang đợi người dùng cho phép.
        let key = sealed.then(|| self.key()).transpose()?;
        let mut connection = self.lock();
        let change = connection.transaction()?;
        for (table, ids) in [("history", &what.history), ("run", &what.runs)] {
            let query =
                format!("UPDATE {table} SET workspace = ?2 WHERE workspace = ?1 AND id = ?3");
            for id in ids {
                change.execute(&query, params![from, to, id])?;
            }
        }
        for monitor in &what.monitors {
            for table in ["monitor", "monitor_point", "run"] {
                let query = format!(
                    "UPDATE OR REPLACE {table} SET workspace = ?2 WHERE workspace = ?1 AND monitor = ?3"
                );
                change.execute(&query, params![from, to, monitor])?;
            }
        }
        for (id, parent) in &what.drafts {
            move_draft(&change, from, to, id, parent.as_ref())?;
        }
        for environment in &what.environments {
            change.execute(
                "UPDATE OR REPLACE env_file SET workspace = ?2
                 WHERE workspace = ?1 AND environment = ?3",
                params![from, to, environment],
            )?;
        }
        for (old, new) in &what.mocks {
            for (table, column) in [("mock_run", "owner"), ("mock_state", "mock")] {
                let query = format!(
                    "UPDATE OR REPLACE {table} SET workspace = ?2, {column} = ?4
                     WHERE workspace = ?1 AND {column} = ?3"
                );
                change.execute(&query, params![from, to, old, new])?;
            }
        }
        if let Some(key) = key {
            for (old, new) in &what.owners {
                reseal(&change, key, old, new, None)?;
            }
            move_tokens(&change, key, from, to, &what.tokens)?;
        }
        change.commit()?;
        Ok(())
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

fn move_draft(
    connection: &Connection,
    from: &str,
    to: &str,
    id: &str,
    parent: Option<&Value>,
) -> Result<(), DbError> {
    let text: Option<String> = connection
        .query_row(
            "SELECT draft FROM draft WHERE workspace = ?1 AND id = ?2",
            [from, id],
            |row| row.get(0),
        )
        .optional()?;
    // Nháp có thể vừa được lưu thành file, khi đó không còn gì để chuyển.
    let Some(text) = text else { return Ok(()) };
    let mut draft: Value = serde_json::from_str(&text)?;
    if let (Some(parent), Some(fields)) = (parent, draft.as_object_mut()) {
        fields.insert("parent".into(), parent.clone());
    }
    connection.execute(
        "UPDATE draft SET workspace = ?3, draft = ?4 WHERE workspace = ?1 AND id = ?2",
        params![from, id, to, draft.to_string()],
    )?;
    Ok(())
}

/// Chỗ niêm phong có tên chủ, nên đổi chủ thì phải niêm phong lại. `only` là tên của một giá trị,
/// trống thì đổi mọi giá trị của chủ cũ.
fn reseal(
    connection: &Connection,
    key: &Key,
    old: &str,
    new: &str,
    only: Option<&str>,
) -> Result<(), DbError> {
    let rows: Vec<(String, Vec<u8>)> = connection
        .prepare("SELECT name, sealed FROM secret WHERE owner = ?1 AND (?2 IS NULL OR name = ?2)")?
        .query_map(params![old, only], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (name, sealed) in rows {
        let value = key.open(&place(old, &name), &sealed)?;
        connection.execute(
            "UPDATE OR REPLACE secret SET owner = ?3, sealed = ?4 WHERE owner = ?1 AND name = ?2",
            params![old, name, new, key.seal(&place(new, &name), &value)?],
        )?;
    }
    Ok(())
}

fn move_tokens(
    connection: &Connection,
    key: &Key,
    from: &str,
    to: &str,
    ids: &[String],
) -> Result<(), DbError> {
    let (old, new) = (tokens::owner(from), tokens::owner(to));
    for id in ids {
        // Mỗi cách lấy chỉ có một token được dùng, và nơi nhận giữ cái nó đang dùng.
        connection.execute(
            "UPDATE token SET workspace = ?2, active = active AND NOT EXISTS (
                 SELECT 1 FROM token other
                 WHERE other.workspace = ?2 AND other.config = token.config AND other.active
             ) WHERE workspace = ?1 AND id = ?3",
            [from, to, id],
        )?;
        reseal(connection, key, &old, &new, Some(id))?;
    }
    for id in ids {
        tokens::use_if_none(connection, to, id)?;
    }
    Ok(())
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

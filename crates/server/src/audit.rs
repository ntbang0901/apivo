//! Nhật ký chỉ thêm, ghi trong cùng giao dịch với việc được ghi. Không bao giờ có token hay giá trị
//! trong `detail`.

use rusqlite::{Connection, params};
use serde_json::Value;

use crate::door::error::Trouble;

/// Một việc đáng ghi.
pub struct Entry<'a> {
    pub team: Option<&'a str>,
    pub actor: Option<&'a str>,
    pub credential: Option<&'a str>,
    pub ip: Option<&'a str>,
    pub act: &'a str,
    /// Dạng `loại:mã`, ví dụ `workspace:w-1`.
    pub place: &'a str,
    pub allowed: bool,
    pub times: i64,
    pub detail: Value,
}

impl Default for Entry<'_> {
    fn default() -> Self {
        Self {
            team: None,
            actor: None,
            credential: None,
            ip: None,
            act: "",
            place: "",
            allowed: true,
            times: 1,
            detail: Value::Null,
        }
    }
}

pub fn write(db: &Connection, at: i64, entry: &Entry) -> Result<(), Trouble> {
    db.prepare_cached(
        "INSERT INTO audit (at, team, actor, credential, ip, act, place, allowed, times, detail)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
    )?
    .execute(params![
        at,
        entry.team,
        entry.actor,
        entry.credential,
        entry.ip,
        entry.act,
        entry.place,
        entry.allowed,
        entry.times,
        entry.detail.to_string(),
    ])?;
    Ok(())
}

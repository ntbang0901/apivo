//! Các bản cũ của một phần tử.

use rusqlite::{OptionalExtension, params};
use s1post_wire::Remote;
use schemars::JsonSchema;
use serde::Serialize;

use super::{Names, REMOTE, Readable, line, pull::Reading, remote, space};
use crate::door::error::Trouble;

const PAGE: usize = 100;

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub seq: i64,
    /// Mili giây từ 1970.
    pub at: i64,
    pub by: String,
    pub deleted: bool,
    /// Sai khi bản này chỉ đổi chỗ đứng.
    pub content_changed: bool,
}

impl Reading<'_> {
    /// Mới nhất trước. Bản từng nằm ở chỗ người này không được đọc thì không kể.
    pub fn versions(
        &self,
        id: &str,
        before: Option<i64>,
        limit: Option<usize>,
    ) -> Result<Vec<Version>, Trouble> {
        let (workspace, _) = space(self.pass)?;
        let limit = limit.unwrap_or(PAGE).clamp(1, PAGE);
        type Found = (i64, i64, String, bool, bool, String);
        let rows: Vec<Found> = self
            .db
            .prepare_cached(
                "SELECT seq, at, changed_by, deleted, content_rev = seq, root FROM item_version
                 WHERE workspace = ?1 AND item = ?2 AND seq < ?3 ORDER BY seq DESC LIMIT ?4",
            )?
            .query_map(
                params![workspace, id, before.unwrap_or(i64::MAX), limit as i64],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )?
            .collect::<rusqlite::Result<_>>()?;
        let mut readable = Readable::new(self.db, self.now, self.who, workspace);
        let mut names = Names::new(self.db, self.now, self.who, self.pass);
        let mut versions = vec![];
        for (seq, at, by, deleted, content_changed, root) in rows {
            if readable.root(&root)? {
                versions.push(Version {
                    seq,
                    at,
                    by: names.of(self.db, &by)?,
                    deleted,
                    content_changed,
                });
            }
        }
        Ok(versions)
    }

    pub fn version(&self, id: &str, seq: i64) -> Result<Remote, Trouble> {
        let (workspace, _) = space(self.pass)?;
        let found = self
            .db
            .prepare_cached(&format!(
                "SELECT item, {REMOTE} FROM item_version WHERE workspace = ?1 AND item = ?2 AND seq = ?3"
            ))?
            .query_row(params![workspace, id, seq], line)
            .optional()?
            .ok_or_else(Trouble::not_found)?;
        let mut readable = Readable::new(self.db, self.now, self.who, workspace);
        if !readable.root(&found.stored.row.root)? {
            return Err(Trouble::not_found());
        }
        let mut names = Names::new(self.db, self.now, self.who, self.pass);
        Ok(remote(self.db, self.blobs, &mut names, found)?.0)
    }
}

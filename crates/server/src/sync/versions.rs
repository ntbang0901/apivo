//! The old versions of an item.

use rusqlite::{OptionalExtension, params};
use s1post_wire::{Remote, Version};

use super::{Names, REMOTE, Readable, line, pull::Reading, remote, space};
use crate::door::error::Trouble;

const PAGE: usize = 100;

impl Reading<'_> {
    /// Newest first. Versions that once sat where this person may not read are not listed.
    pub fn versions(
        &self,
        id: &str,
        before: Option<i64>,
        limit: Option<usize>,
    ) -> Result<Vec<Version>, Trouble> {
        let (workspace, _) = space(self.pass)?;
        let limit = limit.unwrap_or(PAGE).clamp(1, PAGE);
        let mut query = self.db.prepare_cached(
            "SELECT seq, at, changed_by, deleted, content_rev = seq, root FROM item_version
             WHERE workspace = ?1 AND item = ?2 AND seq < ?3 ORDER BY seq DESC",
        )?;
        let mut rows = query.query(params![workspace, id, before.unwrap_or(i64::MAX)])?;
        let mut readable = Readable::new(self.db, self.now, self.who, workspace);
        let mut names = Names::new(self.db, self.now, self.who, self.pass);
        let mut versions = vec![];
        // Count after filtering by rights: a page shorter than `limit` tells the viewer it is the
        // last.
        while versions.len() < limit
            && let Some(row) = rows.next()?
        {
            if readable.root(&row.get::<_, String>(5)?)? {
                versions.push(Version {
                    seq: row.get(0)?,
                    at: row.get(1)?,
                    by: names.of(self.db, &row.get::<_, String>(2)?)?,
                    deleted: row.get(3)?,
                    content_changed: row.get(4)?,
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

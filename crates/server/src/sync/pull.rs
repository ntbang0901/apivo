use std::collections::HashSet;

use rusqlite::{Connection, params};
use s1post_access::{Access, Caller, Pass, need};
use s1post_wire::{MAX_OPS, MAX_PACK_BYTES, News, Page, Pull, Question};

use super::{Line, Names, REMOTE, Readable, line, remote, space, stored};
use crate::{
    data::{Blobs, epoch},
    door::error::Trouble,
};

pub struct Reading<'a> {
    pub db: &'a Connection,
    pub blobs: &'a Blobs,
    pub now: i64,
    pub who: &'a Caller,
    pub pass: &'a Pass<need::See>,
}

impl Reading<'_> {
    pub fn pull(&self, asked: &Pull) -> Result<Page, Trouble> {
        let (workspace, _) = space(self.pass)?;
        if asked.epoch != epoch::current(self.db)? {
            return Err(Trouble::forked());
        }
        self.check_mark(workspace, asked)?;
        let limit = asked
            .limit
            .map_or(MAX_OPS, |n| (n as usize).clamp(1, MAX_OPS));
        let (lines, more) = self.changed_since(workspace, asked.after, limit)?;

        let mut readable = Readable::new(self.db, self.now, self.who, workspace);
        let mut names = Names::new(self.db, self.now, self.who, self.pass);
        let mut items = vec![];
        let mut bytes = 0;
        let mut last = asked.after;
        let mut cut = false;
        for one in lines {
            let (id, seq) = (one.id.clone(), one.seq);
            if readable.root(&one.stored.row.root)? && self.in_its_root(workspace, &one)? {
                let (item, size) = remote(self.db, self.blobs, &mut names, one)?;
                // A page always carries at least one item, or one large item would leave the client
                // stuck.
                if bytes > 0 && bytes + size > MAX_PACK_BYTES {
                    cut = true;
                    break;
                }
                bytes += size;
                items.push(News {
                    id,
                    item: Some(item),
                });
            }
            last = seq;
        }
        let more = more || cut;
        // Read in the same transaction as the rows, so nothing slips in between the two.
        let next = if more { last } else { epoch::seq(self.db)? };
        let (questions, cut_at) = self.questions(workspace, asked.after, next, &mut readable)?;
        let (next, more) = cut_at.map_or((next, more), |seq| (seq, true));
        items.retain(|news| news.item.as_ref().is_none_or(|item| item.seq <= next));
        self.gone_from_sight(workspace, asked.after, next, &mut readable, &mut items)?;
        Ok(Page {
            items,
            questions,
            next,
            more,
        })
    }

    /// Rights changed, or the machine was away so long the server forgot some deletions: pull from
    /// the start.
    fn check_mark(&self, workspace: &str, asked: &Pull) -> Result<(), Trouble> {
        let access = Access {
            db: self.db,
            now: self.now,
        };
        let view = access.view(self.who, workspace);
        let floor: i64 = self
            .db
            .query_row("SELECT floor FROM meta", [], |r| r.get(0))?;
        // An item nobody has touched for long has a number below the cleanup mark, so a pull from
        // the start compares with when it began rather than page by page, or a new machine would
        // never get past the second page.
        if asked.view != view || asked.began.unwrap_or(asked.after) < floor {
            return Err(Trouble::resync(&view, epoch::seq(self.db)?));
        }
        Ok(())
    }

    fn changed_since(
        &self,
        workspace: &str,
        after: i64,
        limit: usize,
    ) -> Result<(Vec<Line>, bool), Trouble> {
        let mut lines: Vec<Line> = self
            .db
            .prepare_cached(&format!(
                "SELECT id, {REMOTE} FROM item WHERE workspace = ?1 AND seq > ?2 ORDER BY seq LIMIT ?3"
            ))?
            .query_map(params![workspace, after, limit as i64 + 1], line)?
            .collect::<rusqlite::Result<_>>()?;
        let more = lines.len() > limit;
        lines.truncate(limit);
        Ok((lines, more))
    }

    /// A `root` column that is wrong even once leaks data, so walk `parent` again to check before
    /// handing anything out.
    fn in_its_root(&self, workspace: &str, one: &Line) -> Result<bool, Trouble> {
        if one.stored.row.deleted {
            return Ok(true);
        }
        let mut at = one.id.clone();
        let mut parent = one.stored.row.place.parent.clone();
        let mut seen = HashSet::new();
        while let Some(up) = parent {
            if !seen.insert(up.clone()) {
                break;
            }
            let Some(above) = stored(self.db, workspace, &up)? else {
                break;
            };
            at = up;
            parent = above.row.place.parent;
        }
        let right = at == one.stored.row.root;
        if !right {
            crate::log::problem(&format!("root column mismatch in workspace {workspace}"));
        }
        Ok(right)
    }

    /// Things moved from where this person can see to where they cannot: report only the ID,
    /// without content.
    fn gone_from_sight(
        &self,
        workspace: &str,
        after: i64,
        next: i64,
        readable: &mut Readable,
        items: &mut Vec<News>,
    ) -> Result<(), Trouble> {
        let left: Vec<(String, String)> = self
            .db
            .prepare_cached(
                "SELECT item, root FROM item_left WHERE workspace = ?1 AND seq > ?2 AND seq <= ?3 ORDER BY seq",
            )?
            .query_map(params![workspace, after, next], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut told: HashSet<String> = items.iter().map(|news| news.id.clone()).collect();
        for (id, old) in left {
            let Some(now) = stored(self.db, workspace, &id)? else {
                continue;
            };
            if readable.root(&old)? && !readable.root(&now.row.root)? && told.insert(id.clone()) {
                items.push(News { id, item: None });
            }
        }
        Ok(())
    }

    /// With the sequence number, to end the page there when the questions hold too much text for
    /// one page.
    fn questions(
        &self,
        workspace: &str,
        after: i64,
        next: i64,
        readable: &mut Readable,
    ) -> Result<(Vec<Question>, Option<i64>), Trouble> {
        let mut query = self.db.prepare_cached(
            "SELECT q.id, q.item, q.fields, q.mine, q.theirs, q.seq, q.settled_at IS NOT NULL, i.root
             FROM question q JOIN item i ON i.workspace = q.workspace AND i.id = q.item
             WHERE q.workspace = ?1 AND q.seq > ?2 AND q.seq <= ?3 ORDER BY q.seq",
        )?;
        let mut rows = query.query(params![workspace, after, next])?;
        let mut questions: Vec<Question> = vec![];
        let mut bytes = 0;
        while let Some(row) = rows.next()? {
            if !readable.root(&row.get::<_, String>(7)?)? {
                continue;
            }
            let (mine, theirs): (String, String) = (row.get(3)?, row.get(4)?);
            bytes += mine.len() + theirs.len();
            if bytes > MAX_PACK_BYTES
                && let Some(last) = questions.last()
            {
                let last = last.seq;
                return Ok((questions, Some(last)));
            }
            questions.push(Question {
                id: row.get(0)?,
                item: row.get(1)?,
                fields: serde_json::from_str(&row.get::<_, String>(2)?)?,
                mine: serde_json::from_str(&mine)?,
                theirs: serde_json::from_str(&theirs)?,
                seq: row.get(5)?,
                settled: row.get(6)?,
                on: 0,
            });
        }
        Ok((questions, None))
    }
}

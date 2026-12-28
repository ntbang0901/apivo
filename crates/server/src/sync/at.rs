//! Items as they were when the server was at a sequence number: the client asks when the server has
//! been rolled back.

use rusqlite::{OptionalExtension, params};
use s1post_wire::{At, MAX_OPS, MAX_PACK_BYTES, News};

use super::{Names, REMOTE, Readable, line, pull::Reading, remote, space, stored};
use crate::{data::epoch, door::error::Trouble};

impl Reading<'_> {
    /// `item` is empty when the server does not know the item, or the caller may not see it, now or
    /// then. The two look the same.
    pub fn at(&self, asked: &At) -> Result<Vec<News>, Trouble> {
        let (workspace, _) = space(self.pass)?;
        if asked.epoch != epoch::current(self.db)? {
            return Err(Trouble::forked());
        }
        if asked.ids.len() > MAX_OPS {
            return Err(Trouble::too_large("ask about at most 500 items at once"));
        }
        let mut readable = Readable::new(self.db, self.now, self.who, workspace);
        let mut names = Names::new(self.db, self.now, self.who, self.pass);
        let mut bytes = 0;
        let mut items = vec![];
        for id in &asked.ids {
            let now = stored(self.db, workspace, id)?;
            let then = self
                .db
                .prepare_cached(&format!(
                    "SELECT item, {REMOTE} FROM item_version
                     WHERE workspace = ?1 AND item = ?2 AND seq <= ?3 ORDER BY seq DESC LIMIT 1"
                ))?
                .query_row(params![workspace, id, asked.seq], line)
                .optional()?;
            let mut item = None;
            if let Some(then) = then {
                let hidden_now = match &now {
                    Some(now) => !readable.root(&now.row.root)?,
                    None => false,
                };
                if !hidden_now && readable.root(&then.stored.row.root)? {
                    let (found, size) = remote(self.db, self.blobs, &mut names, then)?;
                    bytes += size;
                    if bytes > 4 * MAX_PACK_BYTES {
                        return Err(Trouble::too_large(
                            "too much content; ask about fewer items",
                        ));
                    }
                    item = Some(found);
                }
            }
            items.push(News {
                id: id.clone(),
                item,
            });
        }
        Ok(items)
    }
}

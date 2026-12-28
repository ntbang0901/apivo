use std::cell::RefCell;

use rusqlite::Connection;
use s1post_access::{Access, Caller, On, need};
use s1post_wire::{Rights, Row, Tree, Want};

use crate::{door::error::Trouble, sync::stored};

/// The tree and rights the shared rules need. The rules return no errors, so read errors are kept
/// to be checked afterwards.
pub(super) struct Judged<'a> {
    pub db: &'a Connection,
    pub now: i64,
    pub who: &'a Caller,
    pub workspace: &'a str,
    pub failed: RefCell<Option<Trouble>>,
}

impl Judged<'_> {
    fn keep<T: Default>(&self, result: Result<T, Trouble>) -> T {
        result.unwrap_or_else(|error| {
            *self.failed.borrow_mut() = Some(error);
            T::default()
        })
    }
}

impl Tree for Judged<'_> {
    fn row(&self, id: &str) -> Option<Row> {
        self.keep(stored(self.db, self.workspace, id))
            .map(|s| s.row)
    }

    fn has_children(&self, id: &str) -> bool {
        let found = (|| -> Result<bool, Trouble> {
            let mut query = self.db.prepare_cached(
                "SELECT 1 FROM item WHERE workspace = ?1 AND parent = ?2 AND deleted = 0",
            )?;
            Ok(query.exists([self.workspace, id])?)
        })();
        self.keep(found)
    }
}

impl Rights for Judged<'_> {
    fn may(&self, root: &str, want: Want) -> bool {
        let access = Access {
            db: self.db,
            now: self.now,
        };
        let on = On::Item(self.workspace, root);
        let who = self.who;
        let answer = match want {
            Want::See => access.check::<need::See>(who, on).map(drop),
            Want::Edit => access.check::<need::Edit>(who, on).map(drop),
            Want::Remove => access.check::<need::Remove>(who, on).map(drop),
            Want::Create => access
                .check::<need::Create>(who, On::Workspace(self.workspace))
                .map(drop),
        };
        if let Err(s1post_access::Denied::Broken(error)) = &answer {
            *self.failed.borrow_mut() = Some(Trouble::Internal(error.clone()));
        }
        answer.is_ok()
    }
}

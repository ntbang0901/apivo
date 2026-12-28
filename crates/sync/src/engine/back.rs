//! The server just restarted. If it was rolled back, roll the base back to where the server still
//! remembers, so that what this machine knows beyond that becomes unsent changes.

use std::collections::BTreeMap;

use s1post_wire::{Epoch, News, shared_until};

use super::{Engine, Stage};
use crate::{
    rules::broken,
    state::{Disk, Trouble},
};

/// Number of items asked about in one go.
pub(super) const BATCH: usize = 500;

impl Engine {
    pub(super) fn turn_back(
        &mut self,
        disk: &mut impl Disk,
        chain: Vec<Epoch>,
    ) -> Result<(), Trouble> {
        self.stage = Stage::Idle;
        let lost = match self.state.chain.is_empty() {
            true => i64::MAX,
            false => shared_until(&chain, &self.state.chain),
        };
        // No epoch known yet, or just a restart: the pending pack is still usable.
        if self.state.chain.is_empty() || self.state.seen <= lost {
            self.state.chain = chain;
            return self.commit(disk);
        }
        let now = disk.snapshot()?;
        self.adopt(&now);
        self.commit(disk)?;
        let gone = |rev: i64| rev > lost;
        let base = (self.state.base.iter())
            .filter(|(_, base)| gone(base.content_rev) || gone(base.place_rev));
        let held = (self.state.held.iter()).filter(|(_, held)| {
            broken("drop-waiting") || gone(held.remote.content_rev) || gone(held.remote.place_rev)
        });
        let mut waiting: Vec<String> = base
            .map(|(id, _)| id.clone())
            .chain(held.map(|(id, _)| id.clone()))
            .collect();
        waiting.sort();
        waiting.dedup();
        let found = BTreeMap::new();
        self.stage = Stage::Back {
            chain,
            lost,
            waiting,
            found,
        };
        self.apply_back(disk)
    }

    pub(super) fn collect(&mut self, disk: &mut impl Disk, news: Vec<News>) -> Result<(), Trouble> {
        let Stage::Back { waiting, found, .. } = &mut self.stage else {
            return Ok(());
        };
        let asked: Vec<String> = waiting.drain(..waiting.len().min(BATCH)).collect();
        found.extend(asked.into_iter().map(|id| (id, None)));
        found.extend(news.into_iter().map(|news| (news.id, news.item)));
        self.apply_back(disk)
    }

    /// Change state and write once, only after everything has been asked: a dropped connection
    /// midway means starting over.
    fn apply_back(&mut self, disk: &mut impl Disk) -> Result<(), Trouble> {
        let is_complete = matches!(&self.stage, Stage::Back { waiting, .. } if waiting.is_empty());
        if !is_complete {
            return Ok(());
        }
        let Stage::Back {
            chain, lost, found, ..
        } = std::mem::replace(&mut self.stage, Stage::Idle)
        else {
            return Ok(());
        };
        let gone = |rev: i64| rev > lost;
        self.state.outbox = None;
        self.state.seen = lost;
        let ids: Vec<String> = (self.state.base.iter())
            .filter(|(_, base)| gone(base.content_rev) || gone(base.place_rev))
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            let Some(Some(old)) = found.get(&id) else {
                self.state.base.remove(&id);
                continue;
            };
            let Some(base) = self.state.base.get_mut(&id) else {
                continue;
            };
            // Roll back part by part: keep what was not lost, or the old text on this machine would
            // be read as a new edit.
            if gone(base.content_rev) {
                base.kind.clone_from(&old.kind);
                base.content.clone_from(&old.content);
                (base.content_rev, base.deleted) = (old.content_rev, old.deleted);
            }
            if gone(base.place_rev) {
                base.place.clone_from(&old.place);
                base.place_rev = old.place_rev;
            }
        }
        for asking in self.state.questions.values_mut() {
            let seq = asking.question.seq;
            if seq > lost || seq == 0 {
                // The old number belongs to the lost branch. Keeping it would make the next
                // rollback think it is still on
                // the server.
                asking.question.seq = 0;
                asking.question.settled = false;
                asking.unsent = true;
            }
        }
        // What is waiting to be merged may be a change older than the backup; dropping it means
        // never getting it again.
        for (id, mut held) in std::mem::take(&mut self.state.held) {
            let is_lost = broken("drop-waiting")
                || gone(held.remote.content_rev)
                || gone(held.remote.place_rev);
            if !is_lost {
                // Asking again may come after the server has cleaned up, and then it is never
                // mentioned again.
                self.state.held.insert(id, held);
                continue;
            }
            match found.get(&id) {
                Some(Some(old)) => {
                    held.remote = old.clone();
                    self.state.held.insert(id, held);
                }
                // The server does not know this item: its base also belongs to the lost branch.
                _ if broken("drop-waiting") => {}
                _ => drop(self.state.base.remove(&id)),
            }
        }
        self.state.refused.clear();
        self.state.undo.clear();
        self.state.taken.clear();
        self.state.cursor = self.state.cursor.min(lost);
        self.state.chain = chain;
        // The lost branch may have made this machine forget an item entirely (the server cleans up
        // deletion marks) while the backup still has it. Only pulling from the start reveals that.
        if !broken("rewind-without-pull") {
            self.state.view.clear();
        }
        self.commit(disk)
    }
}

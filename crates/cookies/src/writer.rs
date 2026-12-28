use std::collections::HashMap;

use crate::cookie::{Cookie, Entry, Slot};

/// One round of writing. The jar is only swept at the start and at the end, so a response with very many
/// cookies does not stall the thread receiving it.
pub(crate) struct Writer<'a> {
    entries: &'a mut Vec<Entry>,
    places: HashMap<Slot, usize>,
    now: i64,
}

impl<'a> Writer<'a> {
    pub(crate) fn new(entries: &'a mut Vec<Entry>, now: i64) -> Self {
        entries.retain(|e| !e.expired(now));
        let places = entries.iter().enumerate();
        Self {
            places: places.map(|(at, e)| (e.slot(), at)).collect(),
            entries,
            now,
        }
    }

    /// Returns the cookie as stored. A removed cookie stays until the end of the round, so the positions of the
    /// cookies after it do not change.
    pub(crate) fn put(&mut self, mut entry: Entry) -> Cookie {
        let slot = entry.slot();
        let old = self.places.get(&slot).copied();
        if let Some(at) = old {
            entry.created_at(self.entries[at].created_ms());
        }
        let cookie = entry.cookie().clone();
        let expired = entry.expired(self.now);
        match old {
            Some(at) => {
                self.entries[at] = entry;
                if expired {
                    self.places.remove(&slot);
                }
            }
            None if expired => {}
            None => {
                self.places.insert(slot, self.entries.len());
                self.entries.push(entry);
            }
        }
        cookie
    }
}

impl Drop for Writer<'_> {
    fn drop(&mut self) {
        self.entries.retain(|e| !e.expired(self.now));
    }
}

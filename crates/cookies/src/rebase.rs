//! Reconciles two programs writing one jar: the app holds it in memory while the command line reads and writes
//! in between. Overwriting the whole jar would lose the other side's cookies.

use crate::cookie::Entry;
use crate::file::saved;
use crate::jar::{Jar, clock};

impl Jar {
    /// Keeps what this jar changed compared with `base` (last read or written); the rest is taken from
    /// `theirs`, the current shared store.
    pub fn rebase(&self, base: &Jar, theirs: &Jar) {
        let now = clock();
        let base = base.lock().clone();
        let mut all = theirs.lock().clone();
        let mut mine = self.lock();
        mine.retain(|entry| !entry.expired(now));
        for entry in mine.iter() {
            // Compare the written form: `Max-Age` only exists in memory and is gone after reading back.
            let before = find(&base, entry);
            if before.is_some_and(|before| saved(before) == saved(entry)) {
                continue;
            }
            match all.iter_mut().find(|other| other.slot() == entry.slot()) {
                Some(other) => other.clone_from(entry),
                None => all.push(entry.clone()),
            }
        }
        for gone in base.iter().filter(|entry| !entry.expired(now)) {
            if find(&mine, gone).is_none() {
                all.retain(|entry| entry.slot() != gone.slot());
            }
        }
        all.sort_by_key(Entry::created_ms);
        *mine = all;
    }
}

fn find<'a>(entries: &'a [Entry], wanted: &Entry) -> Option<&'a Entry> {
    entries.iter().find(|entry| entry.slot() == wanted.slot())
}

//! Ghép hai chương trình cùng ghi một kho: app giữ kho trong bộ nhớ, còn dòng lệnh đọc và ghi
//! giữa chừng. Ghi đè cả kho là mất cookie của bên kia.

use crate::cookie::Entry;
use crate::file::saved;
use crate::jar::{Jar, clock};

impl Jar {
    /// Cái gì kho này đã đổi so với `base` (bản đọc hay ghi lần cuối) thì giữ, còn lại lấy theo
    /// `theirs`, là bản đang nằm trong kho chung.
    pub fn rebase(&self, base: &Jar, theirs: &Jar) {
        let now = clock();
        let base = base.lock().clone();
        let mut all = theirs.lock().clone();
        let mut mine = self.lock();
        mine.retain(|entry| !entry.expired(now));
        for entry in mine.iter() {
            // So theo dạng ghi ra: `Max-Age` chỉ có trong bộ nhớ, đọc lại từ kho thì không còn.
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

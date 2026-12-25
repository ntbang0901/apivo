use std::collections::HashMap;

use crate::cookie::{Cookie, Entry, Slot};

/// Một lượt ghi. Kho chỉ được quét khi bắt đầu và khi xong, nên một response có rất nhiều cookie
/// không làm đứng luồng đang nhận nó.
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

    /// Trả về cookie như đã ghi. Cookie bị xóa vẫn nằm lại tới cuối lượt, để vị trí của các cookie
    /// sau nó không đổi.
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

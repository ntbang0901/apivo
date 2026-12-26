//! Body của các response mà script còn dùng tới.

use std::collections::HashMap;

use bytes::Bytes;

/// Body nằm ngoài tầm của QuickJS. Nó không biết chúng nặng bao nhiêu nên không tự dọn sớm.
const MIN_HELD_BYTES: usize = 64 * 1024 * 1024;

#[derive(Default)]
pub(crate) struct Bodies {
    kept: HashMap<u32, Bytes>,
    next: u32,
    /// Tổng số byte đang giữ.
    size: usize,
    allowed: usize,
}

impl Bodies {
    pub(crate) fn keep(&mut self, body: Bytes) -> u32 {
        self.next += 1;
        self.size += body.len();
        self.kept.insert(self.next, body);
        self.next
    }

    pub(crate) fn get(&self, id: u32) -> Bytes {
        self.kept.get(&id).cloned().unwrap_or_default()
    }

    /// Gọi khi JavaScript không còn response nào dùng body này.
    pub(crate) fn drop(&mut self, id: u32) {
        if let Some(body) = self.kept.remove(&id) {
            self.size -= body.len();
        }
    }

    pub(crate) fn size(&self) -> usize {
        self.size
    }

    /// Tới lúc phải nhờ QuickJS dọn các response đã bỏ, để body của chúng được trả lại.
    pub(crate) fn hold_too_much(&self) -> bool {
        self.size > self.allowed.max(MIN_HELD_BYTES)
    }

    /// Phần còn lại sau khi dọn là thứ script đang dùng thật, nên lần dọn sau chờ tới khi nó tăng gấp đôi.
    pub(crate) fn allow_more(&mut self) {
        self.allowed = self.size.saturating_mul(2);
    }
}

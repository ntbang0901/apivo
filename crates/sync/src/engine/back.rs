//! Server vừa khởi động lại. Nếu nó đã bị chép lùi thì lùi bản nền về đúng chỗ server còn nhớ, để
//! những gì máy này biết thêm trở thành thay đổi chưa gửi.

use std::collections::BTreeMap;

use s1post_wire::{Epoch, News, shared_until};

use super::{Engine, Stage};
use crate::{
    rules::broken,
    state::{Disk, Trouble},
};

/// Số phần tử hỏi trong một lượt.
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
        // Chưa biết đời nào, hoặc chỉ là tắt mở lại: gói đang chờ vẫn dùng được.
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
            broken("cho-ghep") || gone(held.remote.content_rev) || gone(held.remote.place_rev)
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

    /// Hỏi đủ rồi mới đổi trạng thái và ghi một lần: đứt mạng ở giữa thì làm lại từ đầu.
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
            // Lùi từng phần: phần không bị mất thì giữ, kẻo chữ cũ ở máy bị hiểu là vừa sửa.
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
                // Số cũ là của nhánh đã mất. Giữ lại thì lần chép lùi sau sẽ tưởng nó vẫn còn trên
                // server.
                asking.question.seq = 0;
                asking.question.settled = false;
                asking.unsent = true;
            }
        }
        // Thứ đang chờ ghép có thể là thay đổi cũ hơn bản sao lưu, bỏ đi là không bao giờ nhận lại.
        for (id, mut held) in std::mem::take(&mut self.state.held) {
            let is_lost =
                broken("cho-ghep") || gone(held.remote.content_rev) || gone(held.remote.place_rev);
            if !is_lost {
                // Hỏi lại thì có khi server đã dọn, và sẽ không bao giờ nhắc nữa.
                self.state.held.insert(id, held);
                continue;
            }
            match found.get(&id) {
                Some(Some(old)) => {
                    held.remote = old.clone();
                    self.state.held.insert(id, held);
                }
                // Server không biết phần tử này: bản nền của nó cũng là của nhánh đã mất.
                _ if broken("cho-ghep") => {}
                _ => drop(self.state.base.remove(&id)),
            }
        }
        self.state.refused.clear();
        self.state.undo.clear();
        self.state.taken.clear();
        self.state.cursor = self.state.cursor.min(lost);
        self.state.chain = chain;
        // Nhánh đã mất có thể đã làm máy này quên hẳn một phần tử (server dọn dấu xóa), mà bản sao
        // lưu thì còn nó. Chỉ kéo lại từ đầu mới biết.
        if !broken("lui-khong-keo") {
            self.state.view.clear();
        }
        self.commit(disk)
    }
}

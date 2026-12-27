//! Đã kéo tới trang cuối: ghép, ghi ý định, ghi file, ghi bản nền, đóng gói thứ còn khác.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use s1post_store::Content;
use s1post_wire::{MAX_PACK_BYTES, News, Op, Push, Question};

use super::{Change, ChangeKind, Engine, Stage, Why};
use crate::{
    Node, Snapshot,
    beside::TOO_LARGE,
    ops::operations,
    plan::{Plan, reconcile, stranded, top_down},
    rules::broken,
    state::{Applying, Asking, Disk, Refusal, Refused, Trouble},
};

/// Từ chừng này phần tử biến mất mà không phải do app xóa thì dừng lại hỏi.
const MANY_REMOVALS: usize = 10;
/// Chừa chỗ cho phần vỏ của gói.
const PACK_ROOM: usize = MAX_PACK_BYTES - 64 * 1024;

pub(super) struct Pulled {
    pub got: BTreeMap<String, News>,
    pub questions: Vec<Question>,
    pub next: i64,
    pub view: String,
    /// Kéo lại từ đầu.
    pub full: bool,
}

impl Engine {
    /// Lần trước tắt giữa lúc ghi: cái nào đã ghi xong thì nhận bản nền của nó. Phải làm trước mọi
    /// việc khác, kẻo thứ đồng bộ vừa cất đi bị hiểu là người dùng xóa.
    pub(super) fn adopt(&mut self, now: &Snapshot) {
        for (id, done) in std::mem::take(&mut self.state.applying) {
            let here = side(now, &id);
            if here == done.result {
                match done.base {
                    Some(base) => drop(self.state.base.insert(id, base)),
                    None => drop(self.state.base.remove(&id)),
                }
            } else if here != done.before && here.is_some() && !broken("nhan-muon") {
                // Có người sửa file trong lúc app đang tắt. Không biết họ sửa trên bản cũ hay bản
                // mới, nên coi như không có bản nền: chỗ nào khác server thì hỏi. Kéo lại từ đầu vì
                // tin về phần tử này có thể không còn được nhắc lại.
                self.state.base.remove(&id);
                self.state.view.clear();
            }
        }
    }

    /// `local` là cây ở máy trước khi ghi những gì vừa kéo về.
    fn take_questions(
        &mut self,
        questions: Vec<Question>,
        got: &BTreeMap<String, News>,
        local: &Snapshot,
        open: &mut HashSet<String>,
    ) {
        for question in questions {
            if !question.settled {
                open.insert(question.id.clone());
            }
            // Bản ở máy còn chưa gửi thì mới hơn: hoặc vừa trả lời, hoặc chỗ đụng lại vừa xảy ra ở
            // đây.
            let known = self.state.questions.get(&question.id);
            if known.is_some_and(|known| known.unsent) {
                continue;
            }
            let by = known.map_or_else(|| author(got, &question.item), |known| known.by.clone());
            let at = known.map_or(self.now, |known| known.at);
            let by_theirs = known.is_some_and(|known| known.by_theirs);
            let had = known.map_or_else(|| held_theirs(local, &question), |known| known.had);
            let asking = Asking {
                unsent: false,
                own: false,
                by,
                by_theirs,
                had,
                at,
                question,
            };
            self.state
                .questions
                .insert(asking.question.id.clone(), asking);
        }
    }

    pub(super) fn finish(&mut self, disk: &mut impl Disk, pulled: Pulled) -> Result<(), Trouble> {
        let Pulled {
            mut got,
            questions,
            next,
            view,
            full,
        } = pulled;
        let now = disk.snapshot()?;
        self.adopt(&now);
        if full {
            // Kéo lại từ đầu mà không thấy nhắc tới thì là không còn thấy được.
            let known = (self.state.base.iter()).filter(|(_, base)| !base.deleted);
            for (id, _) in known {
                got.entry(id.clone()).or_insert_with(|| News {
                    id: id.clone(),
                    item: None,
                });
            }
            self.state.refused.clear();
            for asking in self
                .state
                .questions
                .values_mut()
                .filter(|asking| asking.own)
            {
                (asking.own, asking.unsent) = (false, true);
            }
        }
        let touched = |id: &Option<String>| id.as_ref().is_some_and(|id| got.contains_key(id));
        (self.state.refused)
            .retain(|id, refused| !got.contains_key(id) && !touched(&refused.parent));
        self.state.undo.extend(stranded(&self.state, &now));
        let plan = reconcile(&self.state, &now, &got);
        for asking in self.state.questions.values_mut() {
            let item = &asking.question.item;
            if !(asking.question.settled && asking.unsent && got.contains_key(item)) {
                continue;
            }
            // Ghép làm đổi đúng phần tử vừa được chọn: lựa chọn đó không còn đúng với chữ đang có.
            let text = |tree: &Snapshot| tree.get(item).map(|node| node.content.clone());
            if text(&now) != text(&plan.target) && !broken("tra-loi-cu") {
                asking.question.settled = false;
            } else {
                let base = plan.base.get(item);
                asking.question.on = base.map_or(0, |base| base.content_rev);
            }
        }
        for question in &plan.questions {
            // Ghép ra đúng câu cũ thì chỗ đụng đó lại vừa xảy ra, kể cả khi người khác đã trả lời
            // câu cũ mà máy này chưa hay. Nên lúc nào cũng gửi lại là đang mở.
            let own = self.state.questions.get(&question.id);
            let asking = Asking {
                question: question.clone(),
                unsent: true,
                own: own.is_some_and(|asking| asking.own),
                by: author(&got, &question.item),
                by_theirs: true,
                had: false,
                at: self.now,
            };
            self.state.questions.insert(question.id.clone(), asking);
        }
        let changed: BTreeSet<&String> = (now.keys().chain(plan.target.keys()))
            .filter(|id| now.get(*id) != plan.target.get(*id))
            .collect();
        for id in &changed {
            if !plan.held.contains_key(*id) {
                let applying = Applying {
                    before: side(&now, id),
                    result: side(&plan.target, id),
                    base: plan.base.get(*id).cloned(),
                };
                self.state.applying.insert((*id).clone(), applying);
            }
        }
        // Câu hỏi kéo về phải nằm xuống cùng lúc với ý định ghi. Ghi file trước mà tắt máy, rồi
        // server bị chép lùi, thì máy này gửi lại đúng bản đã thắng tạm mà không ai còn biết là nó
        // từng đụng.
        let mut open = HashSet::new();
        let mut late = questions;
        if !broken("hoi-sau") {
            self.take_questions(std::mem::take(&mut late), &got, &now, &mut open);
        }
        if !self.state.applying.is_empty() || !plan.questions.is_empty() {
            self.commit(disk)?;
        }
        let writes = write(disk, &now, &plan, &got)?;
        disk.settle()?;
        self.note(&now, &plan, &changed, &got);
        self.state.applying.clear();
        self.state.undo.clear();
        self.state.taken.clear();
        self.state.base = plan.base.clone();
        self.state.held = plan.held.clone();
        self.state.cursor = next;
        self.state.seen = self.state.seen.max(next);
        self.state.view = view;
        self.drop_hidden_questions(&got, &late, &open, full);
        self.take_questions(late, &got, &now, &mut open);
        self.pack(disk, &plan, writes)
    }

    /// Câu hỏi của phần tử không còn thấy thì bỏ, trừ câu có chữ mới chỉ nằm ở máy này.
    fn drop_hidden_questions(
        &mut self,
        got: &BTreeMap<String, News>,
        late: &[Question],
        open: &HashSet<String>,
        full: bool,
    ) {
        let here: HashSet<&String> = (late.iter().filter(|question| !question.settled))
            .map(|question| &question.id)
            .chain(open)
            .collect();
        let hidden = |item: &str| got.get(item).is_some_and(|news| news.item.is_none());
        self.state.questions.retain(|id, asking| {
            let kept = match asking.question.settled {
                true => !asking.unsent,
                false => asking.unsent || asking.own,
            };
            kept || !(hidden(&asking.question.item) || (full && !here.contains(id)))
        });
    }

    fn note(
        &mut self,
        now: &Snapshot,
        plan: &Plan,
        changed: &BTreeSet<&String>,
        got: &BTreeMap<String, News>,
    ) {
        for id in changed {
            let (before, after) = (now.get(*id), plan.target.get(*id));
            let what = match (before, after) {
                _ if self.state.undo.contains(*id) => ChangeKind::Restored,
                (None, Some(_)) => ChangeKind::Added,
                (Some(_), None) if plan.aside.contains(*id) => ChangeKind::Unseen,
                (Some(_), None) => ChangeKind::Removed,
                (Some(before), Some(after)) if before.content != after.content => {
                    ChangeKind::Updated
                }
                _ => ChangeKind::Moved,
            };
            let Some(node) = after.or(before) else {
                continue;
            };
            let name = node.content.get("name").and_then(serde_json::Value::as_str);
            self.report.changes.push(Change {
                id: (*id).clone(),
                what,
                kind: node.kind.clone(),
                name: name.unwrap_or_default().to_owned(),
                by: author(got, id),
            });
        }
        let notes = &mut self.report.notes;
        notes.questions += plan.notes.questions;
        notes.revived += plan.notes.revived;
        notes.place_lost += plan.notes.place_lost;
        notes.merged_quietly += plan.notes.merged_quietly;
        notes.put_aside += plan.notes.put_aside;
        notes.undone += plan.notes.undone;
    }

    /// Đóng gói những gì còn khác với server, hoặc kết thúc lượt.
    fn pack(&mut self, disk: &mut impl Disk, plan: &Plan, writes: usize) -> Result<(), Trouble> {
        let mut ops = operations(&self.state, &plan.target);
        if disk.unsure() {
            ops.retain(|op| !op.delete);
        }
        let deletes: Vec<String> = (ops.iter().filter(|op| op.delete))
            .map(|op| op.id.clone())
            .collect();
        if deletes.len() >= MANY_REMOVALS {
            let explained = disk.explained(&deletes)?;
            let strange: Vec<String> = (deletes.into_iter())
                .filter(|id| !explained.contains(id) && !self.allowed.contains(id))
                .collect();
            if strange.len() >= MANY_REMOVALS {
                self.stage = Stage::Idle;
                self.stopped = Some(Why::Removals(strange));
                return self.commit(disk);
            }
        }
        let (ops, rest, mut room) = self.fill(ops);
        // Câu hỏi chỉ đi khi nội dung nó nói tới đã ở trên server hoặc nằm ngay trong gói này. Nội
        // dung có thể chưa đi được vì gói đầy, vì file đang hỏng, hay vì folder cha chưa lên được.
        let going: HashSet<&String> = (ops.iter())
            .filter(|op| op.content.is_some() || op.delete)
            .map(|op| &op.id)
            .collect();
        let waits = |question: &Question| {
            let item = &question.item;
            if broken("goi-chia") || going.contains(item) {
                return false;
            }
            if broken("cho-du") {
                return rest.iter().any(|op| op.id == *item && op.content.is_some());
            }
            let base = self.state.base.get(item).filter(|base| !base.deleted);
            match plan.target.get(item) {
                Some(node) if node.broken => true,
                Some(node) => {
                    let refused = self.state.refused.get(item);
                    base.is_none_or(|base| base.content != node.content)
                        && refused.is_none_or(|refused| refused.content != node.content)
                }
                // Lệnh xóa chưa đi: để câu hỏi lên trước thì người khác trả lời xong rồi mới thấy
                // nó bị xóa.
                None => base.is_some(),
            }
        };
        let asked: Vec<Question> = (self.state.questions.values())
            .filter(|asking| asking.unsent && !waits(&asking.question))
            .map(|asking| asking.question.clone())
            .take_while(|question| {
                let size = size(&question.mine) + size(&question.theirs);
                let fits = size <= room || ops.is_empty();
                room = room.saturating_sub(size);
                fits
            })
            .collect();
        let quiet = ops.is_empty() && writes == 0 && asked.is_empty();
        self.stage = if quiet { Stage::Settled } else { Stage::Idle };
        if !ops.is_empty() || !asked.is_empty() {
            self.state.outbox = Some(Push {
                id: uuid::Uuid::new_v4().simple().to_string(),
                epoch: String::new(),
                atomic: false,
                ops,
                questions: asked,
            });
        }
        self.commit(disk)
    }

    /// Chưa vừa gói này thì để gói sau. Phần tử to hơn cả một gói thì không bao giờ gửi được, nên nó
    /// và những thứ nằm trong nó đứng riêng ra, không giữ chân ai.
    fn fill(&mut self, ops: Vec<Op>) -> (Vec<Op>, Vec<Op>, usize) {
        let mut room = PACK_ROOM;
        let (mut going, mut rest) = (vec![], vec![]);
        let mut never: HashSet<String> = HashSet::new();
        for op in ops {
            let unread = |content: &Content| content.contains_key(TOO_LARGE);
            let size = match &op.content {
                Some(content) if unread(content) => usize::MAX,
                content => content.as_ref().map_or(0, size) + 200,
            };
            let parent = op.place.as_ref().and_then(|place| place.parent.clone());
            if size > PACK_ROOM {
                let refused = Refused {
                    content: op.content.clone().unwrap_or_default(),
                    parent,
                    why: Refusal::Invalid,
                };
                self.state.refused.insert(op.id.clone(), refused);
                never.insert(op.id);
            } else if parent.is_some_and(|parent| never.contains(&parent)) {
                never.insert(op.id);
            } else if rest.is_empty() && going.len() < self.pack && size <= room {
                room -= size;
                going.push(op);
            } else {
                rest.push(op);
            }
        }
        (going, rest, room)
    }
}

fn size(content: &Content) -> usize {
    serde_json::to_vec(content).map_or(0, |bytes| bytes.len())
}

fn author(got: &BTreeMap<String, News>, id: &str) -> String {
    let item = got.get(id).and_then(|news| news.item.as_ref());
    item.map(|remote| remote.by.clone()).unwrap_or_default()
}

/// Cây ở máy đang mang đúng những phần mà bên bị ghép đã sửa.
fn held_theirs(local: &Snapshot, question: &Question) -> bool {
    local.get(&question.item).is_some_and(|node| {
        let same = |field: &String| node.content.get(field) == question.theirs.get(field);
        question.fields.iter().all(same)
    })
}

fn side(tree: &Snapshot, id: &str) -> Option<(Content, s1post_wire::Place)> {
    let node: &Node = tree.get(id)?;
    Some((node.content.clone(), node.place.clone()))
}

/// Ghi từ trên xuống, cất từ dưới lên. Trả về số việc đã làm.
fn write(
    disk: &mut impl Disk,
    now: &Snapshot,
    plan: &Plan,
    got: &BTreeMap<String, News>,
) -> Result<usize, Trouble> {
    let mut writes = 0;
    for id in top_down(&plan.target) {
        if let Some(node) = plan.target.get(&id)
            && now.get(&id) != Some(node)
        {
            disk.put(&id, node)?;
            writes += 1;
        }
    }
    for id in top_down(now).iter().rev() {
        if !plan.target.contains_key(id) {
            disk.trash(id, plan.aside.contains(id), &author(got, id))?;
            writes += 1;
        }
    }
    Ok(writes)
}

//! Máy trạng thái: đưa ra lời gọi kế tiếp, nhận câu trả lời, ghi xuống đĩa.

mod back;
mod finish;
mod settle;

use std::collections::{BTreeMap, BTreeSet};

use s1post_wire::{Answer, At, Epoch, News, Page, Pull, Push, Question, Remote};

use crate::{
    Notes, Snapshot,
    rules::broken,
    state::{Asking, Delta, Disk, State, Trouble},
};

#[derive(Clone, Debug)]
pub enum Call {
    Push(Push),
    Pull(Pull),
    Chain,
    At(At),
}

#[derive(Debug)]
pub enum Heard {
    Answer(Answer),
    Page(Page),
    Chain(Vec<Epoch>),
    Items(Vec<News>),
    Forked,
    Resync {
        view: String,
        seq: i64,
    },
    /// Mất mạng: không biết server đã nhận hay chưa.
    Lost,
    /// Khóa đăng nhập không còn dùng được.
    NoKey,
    /// Workspace không còn trên server, hoặc không còn được thấy.
    Gone,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    NoKey,
    Gone,
    /// Nhiều phần tử biến mất mà không phải do app xóa: chờ người dùng trả lời.
    Removals(Vec<String>),
}

#[derive(Debug)]
pub enum Step {
    Call(Call),
    /// Đã khớp với server.
    Done(Report),
    Stop(Why),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Updated,
    Moved,
    Removed,
    /// Rời workspace vì không còn được thấy.
    Unseen,
    /// Được đưa về như trên server, vì việc xóa hay chuyển ở máy này không được nhận.
    Restored,
}

/// Một phần tử vừa đổi theo server.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub id: String,
    pub what: ChangeKind,
    pub kind: String,
    pub name: String,
    pub by: String,
}

/// Những gì đã làm từ lần khớp trước.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub changes: Vec<Change>,
    /// Số thay đổi server đã nhận.
    pub sent: usize,
    pub notes: Notes,
}

enum Stage {
    Idle,
    Pulling {
        got: BTreeMap<String, News>,
        questions: Vec<Question>,
        next: i64,
        view: String,
        began: Option<i64>,
    },
    /// Server đã sang đời khác, phải hỏi các đời của nó.
    Forked,
    /// Server đã bị chép lùi: đang hỏi các phần tử như lúc nó còn nhớ.
    Back {
        chain: Vec<Epoch>,
        lost: i64,
        waiting: Vec<String>,
        found: BTreeMap<String, Option<Remote>>,
    },
    Settled,
}

pub struct Engine {
    state: State,
    /// Bản đã nằm trong chỗ nhớ, để chỉ ghi những dòng đã đổi.
    saved: State,
    stage: Stage,
    stopped: Option<Why>,
    report: Report,
    allowed: BTreeSet<String>,
    now: i64,
    /// Số phần tử tối đa của một trang kéo.
    pub page: u32,
    /// Số thay đổi tối đa của một gói đẩy.
    pub pack: usize,
}

impl Engine {
    /// Nhận ngay những file đang ghi dở, trước khi người dùng kịp sửa thêm trong app.
    pub fn open(disk: &mut impl Disk) -> Result<Self, Trouble> {
        let state = disk.load()?;
        let mut engine = Self {
            saved: state.clone(),
            state,
            stage: Stage::Idle,
            stopped: None,
            report: Report::default(),
            allowed: BTreeSet::new(),
            now: 0,
            page: s1post_wire::MAX_OPS as u32,
            pack: s1post_wire::MAX_OPS,
        };
        engine.recover(disk)?;
        Ok(engine)
    }

    fn recover(&mut self, disk: &mut impl Disk) -> Result<(), Trouble> {
        if !self.state.applying.is_empty() && !broken("nhan-muon") {
            let now = disk.snapshot()?;
            self.adopt(&now);
            self.commit(disk)?;
        }
        Ok(())
    }

    /// Một lượt hỏng giữa chừng thì bỏ hết những gì còn trong bộ nhớ, như vừa mở lại.
    fn reset(&mut self, disk: &mut impl Disk) -> Result<(), Trouble> {
        self.stage = Stage::Idle;
        self.state = disk.load()?;
        self.saved = self.state.clone();
        self.recover(disk)
    }

    fn commit(&mut self, disk: &mut impl Disk) -> Result<(), Trouble> {
        let delta = Delta::between(&self.saved, &self.state);
        if !delta.is_empty() {
            disk.commit(&delta)?;
            delta.apply_to(&mut self.saved);
        }
        Ok(())
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// Giờ hiện tại, mili giây, để ghi lúc nghe tới một câu hỏi.
    pub fn clock(&mut self, now: i64) {
        self.now = now;
    }

    fn epoch(&self) -> String {
        let last = self.state.chain.last();
        last.map(|epoch| epoch.id.clone()).unwrap_or_default()
    }

    pub fn next_step(&mut self) -> Step {
        if let Some(why) = &self.stopped {
            return Step::Stop(why.clone());
        }
        let epoch = self.epoch();
        match &self.stage {
            Stage::Forked => return Step::Call(Call::Chain),
            Stage::Back {
                chain,
                lost,
                waiting,
                ..
            } => {
                let at = At {
                    epoch: chain.last().map(|last| last.id.clone()).unwrap_or_default(),
                    seq: *lost,
                    ids: waiting.iter().take(back::BATCH).cloned().collect(),
                };
                return Step::Call(Call::At(at));
            }
            _ => {}
        }
        if let Some(push) = &self.state.outbox {
            let mut push = push.clone();
            push.epoch = epoch;
            return Step::Call(Call::Push(push));
        }
        if matches!(self.stage, Stage::Settled) {
            self.stage = Stage::Idle;
            return Step::Done(std::mem::take(&mut self.report));
        }
        if matches!(self.stage, Stage::Idle) {
            let held = self.state.held.iter().map(|(id, held)| {
                let news = News {
                    id: id.clone(),
                    item: Some(held.remote.clone()),
                };
                (id.clone(), news)
            });
            self.stage = Stage::Pulling {
                got: held.collect(),
                questions: vec![],
                next: self.state.cursor,
                view: self.state.view.clone(),
                began: None,
            };
        }
        let Stage::Pulling {
            next, view, began, ..
        } = &self.stage
        else {
            unreachable!("mọi chặng khác đã trả lời ở trên");
        };
        Step::Call(Call::Pull(Pull {
            epoch,
            view: view.clone(),
            after: *next,
            limit: Some(self.page),
            began: *began,
        }))
    }

    pub fn hear(&mut self, disk: &mut impl Disk, heard: Heard) -> Result<(), Trouble> {
        let done = self.take_in(disk, heard);
        if done.is_err() {
            self.reset(disk)?;
        }
        done
    }

    fn take_in(&mut self, disk: &mut impl Disk, heard: Heard) -> Result<(), Trouble> {
        match heard {
            Heard::Lost => match self.stage {
                Stage::Pulling { .. } => self.stage = Stage::Idle,
                Stage::Back { .. } => self.stage = Stage::Forked,
                _ => {}
            },
            Heard::NoKey => self.stop(Why::NoKey),
            Heard::Gone => self.stop(Why::Gone),
            Heard::Forked => self.stage = Stage::Forked,
            Heard::Resync { view, seq } => {
                // Quyền có thể đổi rồi đổi lại trong lúc đang ghi dở. Dấu cũ không còn nói đúng thư
                // mục này nữa, nên bỏ nó trước khi ghi file đầu tiên.
                if !broken("dau") {
                    self.state.view.clear();
                }
                self.stage = Stage::Pulling {
                    got: BTreeMap::new(),
                    questions: vec![],
                    next: 0,
                    view,
                    began: Some(seq),
                };
            }
            Heard::Answer(answer) => self.settle(disk, &answer)?,
            Heard::Chain(chain) => self.turn_back(disk, chain)?,
            Heard::Items(news) => self.collect(disk, news)?,
            Heard::Page(page) => {
                let Stage::Pulling {
                    mut got,
                    mut questions,
                    view,
                    began,
                    ..
                } = std::mem::replace(&mut self.stage, Stage::Idle)
                else {
                    return Ok(());
                };
                // Nhớ ngay lúc nghe, vì tin này có thể được ghi xuống file rồi máy tắt trước khi xong.
                self.state.seen = self.state.seen.max(page.next);
                got.extend(page.items.into_iter().map(|news| (news.id.clone(), news)));
                questions.extend(page.questions);
                if page.more {
                    self.stage = Stage::Pulling {
                        got,
                        questions,
                        next: page.next,
                        view,
                        began,
                    };
                } else {
                    let full = began.is_some();
                    self.finish(
                        disk,
                        finish::Pulled {
                            got,
                            questions,
                            next: page.next,
                            view,
                            full,
                        },
                    )?;
                }
            }
        }
        Ok(())
    }

    fn stop(&mut self, why: Why) {
        self.stage = Stage::Idle;
        self.stopped = Some(why);
    }

    /// Đăng nhập lại xong, hoặc người dùng bấm thử lại.
    pub fn resume(&mut self) {
        self.stopped = None;
        self.stage = Stage::Idle;
    }

    /// Người dùng xác nhận đúng là đã xóa những phần tử đang chờ.
    pub fn allow_removals(&mut self) {
        if let Some(Why::Removals(ids)) = self.stopped.take() {
            self.allowed.extend(ids);
        }
        self.stage = Stage::Idle;
    }

    /// Những phần tử biến mất đã tự về đủ (cắm lại ổ đĩa, đổi lại nhánh Git) thì thôi chờ người dùng.
    /// Trả về những phần tử còn đang chờ.
    pub fn recheck_removals(&mut self, local: &Snapshot) -> Vec<String> {
        let Some(Why::Removals(ids)) = &mut self.stopped else {
            return vec![];
        };
        ids.retain(|id| !local.contains_key(id));
        let missing = ids.clone();
        if missing.is_empty() {
            self.resume();
        }
        missing
    }

    /// Người dùng muốn lấy lại: ghi lại từ bản nền ở lượt sau.
    pub fn restore_removals(&mut self, disk: &mut impl Disk) -> Result<(), Trouble> {
        if let Some(Why::Removals(ids)) = self.stopped.take() {
            self.state.undo.extend(ids);
        }
        self.stage = Stage::Idle;
        self.commit(disk)
    }

    /// Người dùng đã chọn xong một câu hỏi. Gọi sau khi file đã mang bản được chọn.
    pub fn answer(&mut self, disk: &mut impl Disk, id: &str) -> Result<(), Trouble> {
        let Some(asking) = self.state.questions.get_mut(id) else {
            return Ok(());
        };
        if asking.own {
            self.state.questions.remove(id);
        } else {
            let base = self.state.base.get(&asking.question.item);
            asking.question.on = base.map_or(0, |base| base.content_rev);
            asking.question.settled = true;
            asking.unsent = true;
        }
        self.commit(disk)
    }

    /// Hoàn tác một lần chọn: câu hỏi mở lại như trước khi chọn.
    pub fn reopen(&mut self, disk: &mut impl Disk, mut asking: Asking) -> Result<(), Trouble> {
        asking.question.settled = false;
        asking.unsent |= !asking.own;
        let id = asking.question.id.clone();
        self.state.questions.insert(id, asking);
        self.commit(disk)
    }
}

//! The state machine: offers the next call, takes the answer, writes to disk.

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
    /// No network: unknown whether the server received it.
    Lost,
    /// The sign-in token no longer works.
    NoKey,
    /// The workspace is no longer on the server, or can no longer be seen.
    Gone,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    NoKey,
    Gone,
    /// Many items vanished without the app deleting them: waiting for the user to answer.
    Removals(Vec<String>),
}

#[derive(Debug)]
pub enum Step {
    Call(Call),
    /// In step with the server.
    Done(Report),
    Stop(Why),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Updated,
    Moved,
    Removed,
    /// Left the workspace because it can no longer be seen.
    Unseen,
    /// Put back as on the server, because a delete or move on this machine was not accepted.
    Restored,
}

/// An item that just changed to follow the server.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub id: String,
    pub what: ChangeKind,
    pub kind: String,
    pub name: String,
    pub by: String,
}

/// What was done since the last time both sides matched.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub changes: Vec<Change>,
    /// Number of changes the server accepted.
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
    /// The server is on another epoch; its epochs have to be asked for.
    Forked,
    /// The server was rolled back: asking for items as it still remembers them.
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
    /// The copy already in the store, so only changed rows are written.
    saved: State,
    stage: Stage,
    stopped: Option<Why>,
    report: Report,
    allowed: BTreeSet<String>,
    now: i64,
    /// Largest number of items in one pull page.
    pub page: u32,
    /// Largest number of changes in one push pack.
    pub pack: usize,
}

impl Engine {
    /// Take in half-written files right away, before the user can edit them further in the app.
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
        if !self.state.applying.is_empty() && !broken("adopt-late") {
            let now = disk.snapshot()?;
            self.adopt(&now);
            self.commit(disk)?;
        }
        Ok(())
    }

    /// A run that fails midway drops everything left in memory, as if just reopened.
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

    /// The current time in milliseconds, to record when a question was heard of.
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
            unreachable!("every other stage was answered above");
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
                // Rights can change and change back while writing is under way. The old mark no
                // longer describes this folder correctly, so drop it before writing the first file.
                if !broken("mark") {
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
                // Remember it as soon as it is heard, because this news may be written to file and
                // the machine stop before finishing.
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

    /// Signed in again, or the user pressed retry.
    pub fn resume(&mut self) {
        self.stopped = None;
        self.stage = Stage::Idle;
    }

    /// The user confirms that the waiting items really were deleted.
    pub fn allow_removals(&mut self) {
        if let Some(Why::Removals(ids)) = self.stopped.take() {
            self.allowed.extend(ids);
        }
        self.stage = Stage::Idle;
    }

    /// Stop waiting for the user once the vanished items are all back by themselves (drive plugged
    /// in again, Git branch switched back). Returns the items still waiting.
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

    /// The user wants them back: rewrite from the base on the next run.
    pub fn restore_removals(&mut self, disk: &mut impl Disk) -> Result<(), Trouble> {
        if let Some(Why::Removals(ids)) = self.stopped.take() {
            self.state.undo.extend(ids);
        }
        self.stage = Stage::Idle;
        self.commit(disk)
    }

    /// The user has settled a question. Call after the file holds the chosen version.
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

    /// Undoes a choice: the question opens again as it was before.
    pub fn reopen(&mut self, disk: &mut impl Disk, mut asking: Asking) -> Result<(), Trouble> {
        asking.question.settled = false;
        asking.unsent |= !asking.own;
        let id = asking.question.id.clone();
        self.state.questions.insert(id, asking);
        self.commit(disk)
    }
}

//! The last page has been pulled: merge, record intent, write files, record the base, pack what
//! still differs.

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

/// When this many items vanish without the app deleting them, stop and ask.
const MANY_REMOVALS: usize = 10;
/// Room left for the envelope of a pack.
const PACK_ROOM: usize = MAX_PACK_BYTES - 64 * 1024;

pub(super) struct Pulled {
    pub got: BTreeMap<String, News>,
    pub questions: Vec<Question>,
    pub next: i64,
    pub view: String,
    /// Pull again from the start.
    pub full: bool,
}

impl Engine {
    /// The last run stopped while writing: for whatever was written, take its base. This has to
    /// happen before anything else, or what sync put away would be read as deleted by the user.
    pub(super) fn adopt(&mut self, now: &Snapshot) {
        for (id, done) in std::mem::take(&mut self.state.applying) {
            let here = side(now, &id);
            if here == done.result {
                match done.base {
                    Some(base) => drop(self.state.base.insert(id, base)),
                    None => drop(self.state.base.remove(&id)),
                }
            } else if here != done.before && here.is_some() && !broken("adopt-late") {
                // Someone edited the file while the app was closed. There is no telling whether
                // they edited the old or the new version, so treat it as having no base: ask
                // wherever it differs from the server. Pull from the start because news of this
                // item may never be repeated.
                self.state.base.remove(&id);
                self.state.view.clear();
            }
        }
    }

    /// `local` is the tree on this machine before what was just pulled is written.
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
            // An unsent copy on this machine is newer: either it was just answered, or the clash
            // just happened again here.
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
            // Not mentioned when pulling from the start means it can no longer be seen.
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
        let blocked = (got.iter())
            .filter(|(_, news)| {
                let remote = news.item.as_ref().filter(|remote| !remote.deleted);
                remote.is_some_and(|remote| disk.is_blocked(&remote.content))
            })
            .map(|(id, _)| id.clone())
            .collect();
        let plan = reconcile(&self.state, &now, &got, &blocked);
        for asking in self.state.questions.values_mut() {
            let item = &asking.question.item;
            if !(asking.question.settled && asking.unsent && got.contains_key(item)) {
                continue;
            }
            // The merge changed the very item that was just chosen: that choice no longer matches
            // the current text.
            let text = |tree: &Snapshot| tree.get(item).map(|node| node.content.clone());
            if text(&now) != text(&plan.target) && !broken("old-answer") {
                asking.question.settled = false;
            } else {
                let base = plan.base.get(item);
                asking.question.on = base.map_or(0, |base| base.content_rev);
            }
        }
        for question in &plan.questions {
            // Merging into the same old question means the clash happened again, even if someone
            // else answered the old one and this machine has not heard. So always resend it as
            // open.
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
        // Pulled questions have to be stored together with the write intent. If files were written
        // first, the machine then stopped and the server was rolled back, this machine would resend
        // the version that provisionally won, and nobody would know it had ever clashed.
        let mut open = HashSet::new();
        let mut late = questions;
        if !broken("ask-later") {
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

    /// Drop questions of items no longer visible, except those with new text that only lives on
    /// this machine.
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

    /// Pack what still differs from the server, or end the run.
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
        // A question only goes once the content it talks about is on the server or in this very
        // pack. The content may not have gone yet because the pack is full, the file is broken, or
        // the parent folder is not up yet.
        let going: HashSet<&String> = (ops.iter())
            .filter(|op| op.content.is_some() || op.delete)
            .map(|op| &op.id)
            .collect();
        let waits = |question: &Question| {
            let item = &question.item;
            if broken("split-pack") || going.contains(item) {
                return false;
            }
            if broken("room-enough") {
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
                // The delete has not gone yet: sending the question first would let someone answer
                // it and only then see it deleted.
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

    /// What does not fit this pack goes in the next. An item larger than a whole pack can never be
    /// sent, so it and what is inside it are set aside without holding anyone up.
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

/// The tree here carries exactly the parts that the merged side edited.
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

/// Write from the top down, put away from the bottom up. Returns the number of operations done.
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

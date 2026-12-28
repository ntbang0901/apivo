//! The server has answered the pending pack.

use s1post_wire::{Answer, Asked, Outcome};

use super::Engine;
use crate::{
    rules::broken,
    state::{Base, Disk, GLOBALS, MANIFEST, Refusal, Refused, Trouble},
};

impl Engine {
    pub(super) fn settle(&mut self, disk: &mut impl Disk, answer: &Answer) -> Result<(), Trouble> {
        self.state.seen = self.state.seen.max(answer.seq);
        let Some(push) = self.state.outbox.take() else {
            return Ok(());
        };
        for (op, outcome) in push.ops.iter().zip(&answer.ops) {
            let old = self.state.base.get(&op.id);
            let alive = old.is_some_and(|base| !base.deleted);
            let refused = |why| Refused {
                content: op.content.clone().unwrap_or_default(),
                parent: op.place.as_ref().and_then(|place| place.parent.clone()),
                why,
            };
            match outcome {
                // Only take the number of the part just sent. The other part may have changed on
                // the server without this machine having pulled it.
                &Outcome::Done {
                    content_rev,
                    place_rev,
                } => {
                    let sent_content = op.content.is_some() || op.delete;
                    let sent_place = op.place.is_some() || op.delete;
                    let content = op
                        .content
                        .clone()
                        .or_else(|| old.map(|old| old.content.clone()));
                    let place = op
                        .place
                        .clone()
                        .or_else(|| old.map(|old| old.place.clone()));
                    let (Some(content), Some(place)) = (content, place) else {
                        continue;
                    };
                    let kind = match old {
                        Some(old) if op.content.is_none() => old.kind.clone(),
                        _ => op.kind.clone(),
                    };
                    let base = Base {
                        kind,
                        content,
                        place,
                        content_rev: match old {
                            Some(old) if !sent_content => old.content_rev,
                            _ => content_rev,
                        },
                        place_rev: match old {
                            Some(old) if !sent_place => old.place_rev,
                            _ => place_rev,
                        },
                        deleted: op.delete,
                    };
                    self.state.base.insert(op.id.clone(), base);
                    self.state.refused.remove(&op.id);
                    self.report.sent += 1;
                }
                Outcome::Denied if op.delete || (alive && op.place.is_some()) => {
                    self.state.undo.insert(op.id.clone());
                }
                Outcome::Denied => {
                    let refused = refused(Refusal::Denied);
                    self.state.refused.insert(op.id.clone(), refused);
                }
                Outcome::Invalid => {
                    let refused = refused(Refusal::Invalid);
                    self.state.refused.insert(op.id.clone(), refused);
                }
                // The two fixed IDs are never put away: keep them on this machine and stop sending.
                Outcome::Taken if op.id == GLOBALS || op.id == MANIFEST => {
                    let refused = refused(Refusal::Denied);
                    self.state.refused.insert(op.id.clone(), refused);
                }
                Outcome::Taken => {
                    self.state.taken.insert(op.id.clone());
                }
                _ => {}
            }
        }
        // If rights change and change back before the next pull, the mark looks unchanged. Then
        // what was just refused is never sent again, and a question just sent never hears that
        // someone answered it.
        let refused = (answer.ops.iter())
            .any(|outcome| matches!(outcome, Outcome::Denied | Outcome::Taken))
            || answer.questions.contains(&Asked::Refused);
        if (refused || !broken("mark-changed")) && answer.view != self.state.view {
            self.state.view.clear();
        }
        for (question, accepted) in push.questions.iter().zip(&answer.questions) {
            let Some(asking) = self.state.questions.get_mut(&question.id) else {
                continue;
            };
            // Answered while the pack carrying the question was still on its way: the answer is
            // still waiting to be sent.
            if *accepted == Asked::Later || asking.question.settled != question.settled {
                continue;
            }
            asking.unsent = false;
            match (question.settled, *accepted) {
                // Keep answered ones too: if the server is rolled back the answer is lost and has
                // to be asked again.
                (true, Asked::Done) => asking.question.seq = answer.seq,
                (true, Asked::Open) => asking.question.settled = false,
                // Without the right to edit the item there is no right to answer for it either.
                // Drop the question here and pull from the start: if the item is still visible, the
                // question comes back on its own.
                (true, _) => {
                    self.state.questions.remove(&question.id);
                    self.state.view.clear();
                }
                // Refused before, accepted now: no longer treat it as existing only on this
                // machine.
                (false, Asked::Done) if broken("own-question") => {}
                (false, Asked::Done) => asking.own = false,
                (false, _) => asking.own = true,
            }
        }
        self.commit(disk)
    }
}

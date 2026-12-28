//! Server đã trả lời gói đang chờ.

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
                // Chỉ nhận số của phần mình vừa gửi. Phần kia có thể đã đổi trên server mà máy này
                // chưa kéo.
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
                // Hai ID cố định không được cất đi: giữ ở máy, thôi gửi.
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
        // Quyền đổi rồi đổi lại trước lần kéo tới thì dấu nhìn như chưa từng đổi. Khi đó thứ vừa bị
        // từ chối không bao giờ được gửi lại, và câu hỏi vừa gửi lên không bao giờ nghe được là đã
        // có người trả lời.
        let refused = (answer.ops.iter())
            .any(|outcome| matches!(outcome, Outcome::Denied | Outcome::Taken))
            || answer.questions.contains(&Asked::Refused);
        if (refused || !broken("dau-doi")) && answer.view != self.state.view {
            self.state.view.clear();
        }
        for (question, accepted) in push.questions.iter().zip(&answer.questions) {
            let Some(asking) = self.state.questions.get_mut(&question.id) else {
                continue;
            };
            // Vừa trả lời trong lúc gói mang câu hỏi còn đang đi: câu trả lời vẫn chờ gửi.
            if *accepted == Asked::Later || asking.question.settled != question.settled {
                continue;
            }
            asking.unsent = false;
            match (question.settled, *accepted) {
                // Giữ lại cả câu đã trả lời: server bị chép lùi thì câu trả lời mất, phải hỏi lại.
                (true, Asked::Done) => asking.question.seq = answer.seq,
                (true, Asked::Open) => asking.question.settled = false,
                // Không được sửa phần tử thì cũng không được trả lời hộ. Bỏ câu ở máy rồi kéo lại
                // từ đầu: còn thấy được phần tử đó thì câu hỏi tự về lại.
                (true, _) => {
                    self.state.questions.remove(&question.id);
                    self.state.view.clear();
                }
                // Từng bị từ chối, nay nhận: thôi coi là câu chỉ có ở máy này.
                (false, Asked::Done) if broken("cau-rieng") => {}
                (false, Asked::Done) => asking.own = false,
                (false, _) => asking.own = true,
            }
        }
        self.commit(disk)
    }
}

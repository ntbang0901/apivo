//! Đổi qua lại giữa trạng thái của máy đồng bộ và các dòng trong SQLite.

use std::{collections::HashMap, path::PathBuf};

use s1post_local::{SyncRow, SyncRows};
use s1post_sync::{Applying, Asking, Base, Delta, Held, Refusal, Refused, State};
use s1post_wire::{Content, Place, Push, Question, digest};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::ApiError;

/// Phần của một câu hỏi không có cột riêng.
#[derive(Serialize, Deserialize)]
struct Body {
    fields: Vec<String>,
    mine: Content,
    theirs: Content,
    by: String,
    #[serde(default)]
    by_theirs: bool,
    #[serde(default)]
    had: bool,
    at: i64,
}

const UNDO: &str = "undo";
const TAKEN: &str = "taken";
const DENIED: &str = "denied";
const INVALID: &str = "invalid";

fn text<T: Serialize>(value: &T) -> Result<String, ApiError> {
    Ok(serde_json::to_string(value)?)
}

fn parse<T: DeserializeOwned>(text: &str) -> Result<T, ApiError> {
    Ok(serde_json::from_str(text)?)
}

/// Trạng thái đã cất, và chỗ từng file nằm ở lần cuối.
pub(crate) fn state(rows: SyncRows) -> Result<(State, HashMap<PathBuf, String>), ApiError> {
    let mut state = State::default();
    let mut paths = HashMap::new();
    for row in rows.rows {
        match row {
            SyncRow::Head {
                cursor,
                seen,
                view,
                chain,
            } => {
                state.cursor = cursor;
                state.seen = seen;
                state.view = view;
                state.chain = parse(&chain)?;
            }
            SyncRow::Base {
                item,
                kind,
                parent,
                position,
                content,
                content_rev,
                place_rev,
                deleted,
                ..
            } => {
                let base = Base {
                    kind,
                    place: Place {
                        parent,
                        order: position,
                    },
                    content: parse(&content)?,
                    content_rev,
                    place_rev,
                    deleted,
                };
                state.base.insert(item, base);
            }
            SyncRow::Path { item, path } => {
                paths.extend(path.map(|path| (PathBuf::from(path), item)));
            }
            SyncRow::Applying {
                item,
                before,
                result,
                base,
            } => {
                let applying = Applying {
                    before: before.as_deref().map(parse).transpose()?,
                    result: result.as_deref().map(parse).transpose()?,
                    base: base.as_deref().map(parse).transpose()?,
                };
                state.applying.insert(item, applying);
            }
            SyncRow::Held {
                item,
                reason,
                remote,
            } => {
                let held = Held {
                    reason: parse(&reason)?,
                    remote: parse(&remote)?,
                };
                state.held.insert(item, held);
            }
            SyncRow::Outbox { body, .. } => state.outbox = Some(parse::<Push>(&body)?),
            SyncRow::Question {
                id,
                item,
                body,
                seq,
                settled,
                settled_on,
                unsent,
                own,
            } => {
                let body: Body = parse(&body)?;
                let asking = Asking {
                    question: Question {
                        id: id.clone(),
                        item,
                        fields: body.fields,
                        mine: body.mine,
                        theirs: body.theirs,
                        seq,
                        settled,
                        on: settled_on.unwrap_or_default(),
                    },
                    unsent,
                    own,
                    by: body.by,
                    by_theirs: body.by_theirs,
                    had: body.had,
                    at: body.at,
                };
                state.questions.insert(id, asking);
            }
            SyncRow::Refused {
                item,
                why,
                content,
                parent,
            } => match why.as_str() {
                UNDO => drop(state.undo.insert(item)),
                TAKEN => drop(state.taken.insert(item)),
                why => {
                    let refused = Refused {
                        content: content
                            .as_deref()
                            .map(parse)
                            .transpose()?
                            .unwrap_or_default(),
                        parent,
                        why: if why == INVALID {
                            Refusal::Invalid
                        } else {
                            Refusal::Denied
                        },
                    };
                    state.refused.insert(item, refused);
                }
            },
            SyncRow::NoBase(_)
            | SyncRow::NoApplying(_)
            | SyncRow::NoHeld(_)
            | SyncRow::NoOutbox
            | SyncRow::NoQuestion(_)
            | SyncRow::NoRefused { .. }
            | SyncRow::ClearRefused { .. } => {}
        }
    }
    Ok((state, paths))
}

pub(crate) fn changes(delta: &Delta) -> Result<Vec<SyncRow>, ApiError> {
    let mut rows = vec![];
    if let Some(head) = &delta.head {
        rows.push(SyncRow::Head {
            cursor: head.cursor,
            seen: head.seen,
            view: head.view.clone(),
            chain: text(&head.chain)?,
        });
    }
    for (item, base) in &delta.base {
        rows.push(match base {
            Some(base) => SyncRow::Base {
                item: item.clone(),
                kind: base.kind.clone(),
                parent: base.place.parent.clone(),
                position: base.place.order,
                digest: digest(&base.content).to_vec(),
                content: text(&base.content)?,
                content_rev: base.content_rev,
                place_rev: base.place_rev,
                deleted: base.deleted,
            },
            None => SyncRow::NoBase(item.clone()),
        });
    }
    for (item, applying) in &delta.applying {
        rows.push(match applying {
            Some(applying) => SyncRow::Applying {
                item: item.clone(),
                before: applying.before.as_ref().map(text).transpose()?,
                result: applying.result.as_ref().map(text).transpose()?,
                base: applying.base.as_ref().map(text).transpose()?,
            },
            None => SyncRow::NoApplying(item.clone()),
        });
    }
    for (item, held) in &delta.held {
        rows.push(match held {
            Some(held) => SyncRow::Held {
                item: item.clone(),
                reason: text(&held.reason)?,
                remote: text(&held.remote)?,
            },
            None => SyncRow::NoHeld(item.clone()),
        });
    }
    match &delta.outbox {
        Some(Some(push)) => rows.push(SyncRow::Outbox {
            id: push.id.clone(),
            body: text(push)?,
        }),
        Some(None) => rows.push(SyncRow::NoOutbox),
        None => {}
    }
    for (id, asking) in &delta.questions {
        rows.push(match asking {
            Some(asking) => {
                let question = &asking.question;
                SyncRow::Question {
                    id: id.clone(),
                    item: question.item.clone(),
                    body: text(&Body {
                        fields: question.fields.clone(),
                        mine: question.mine.clone(),
                        theirs: question.theirs.clone(),
                        by: asking.by.clone(),
                        by_theirs: asking.by_theirs,
                        had: asking.had,
                        at: asking.at,
                    })?,
                    seq: question.seq,
                    settled: question.settled,
                    settled_on: Some(question.on),
                    unsent: asking.unsent,
                    own: asking.own,
                }
            }
            None => SyncRow::NoQuestion(id.clone()),
        });
    }
    for (item, refused) in &delta.refused {
        for why in [DENIED, INVALID] {
            rows.push(SyncRow::NoRefused {
                item: item.clone(),
                why: why.into(),
            });
        }
        if let Some(refused) = refused {
            let why = match refused.why {
                Refusal::Denied => DENIED,
                Refusal::Invalid => INVALID,
            };
            rows.push(SyncRow::Refused {
                item: item.clone(),
                why: why.into(),
                content: Some(text(&refused.content)?),
                parent: refused.parent.clone(),
            });
        }
    }
    for (why, set) in [(UNDO, &delta.undo), (TAKEN, &delta.taken)] {
        let Some(set) = set else { continue };
        rows.push(SyncRow::ClearRefused { why: why.into() });
        rows.extend(set.iter().map(|item| SyncRow::Refused {
            item: item.clone(),
            why: why.into(),
            content: None,
            parent: None,
        }));
    }
    Ok(rows)
}

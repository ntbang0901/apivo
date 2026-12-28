use std::cell::RefCell;

use rusqlite::{OptionalExtension, params};
use s1post_access::{Access, Caller, Pass, need};
use s1post_wire::{Answer, Asked, MAX_OPS, Op, Outcome, Push, Row, Verdict, fault, judge};
use serde_json::json;

use super::{Stored, ask, space, stored};
use crate::{
    audit,
    data::{Tx, clean, epoch},
    door::error::Trouble,
};

mod judged;

use judged::Judged;

/// A pack being received.
pub(super) struct Receiving<'a, 'b> {
    pub tx: &'a Tx<'b>,
    pub who: &'a Caller,
    pub workspace: &'a str,
    pub team: &'a str,
}

pub struct Received {
    pub answer: Answer,
    /// This pack was already received; this is the earlier answer.
    pub again: bool,
}

/// The whole pack in one job of the writer: rights are asked in this very transaction.
pub fn push(
    tx: &Tx,
    who: &Caller,
    pass: &Pass<need::See>,
    push: &Push,
) -> Result<Received, Trouble> {
    let (workspace, team) = space(pass)?;
    let receiving = Receiving {
        tx,
        who,
        workspace,
        team,
    };
    if push.epoch != epoch::current(tx.db)? {
        return Err(Trouble::forked());
    }
    if push.id.is_empty() || push.id.len() > 100 {
        return Err(Trouble::invalid_field(
            "id",
            "a pack ID must be 1 to 100 characters",
        ));
    }
    if push.ops.len() > MAX_OPS || push.questions.len() > MAX_OPS {
        return Err(Trouble::too_large(
            "one pack holds at most 500 items and 500 questions",
        ));
    }
    if let Some(answer) = receiving.answered(&push.id)? {
        return Ok(Received {
            answer,
            again: true,
        });
    }
    clean::mark_day(tx)?;
    let before = epoch::seq(tx.db)?;

    tx.db.execute_batch("SAVEPOINT pack")?;
    let mut outcomes = Vec::with_capacity(push.ops.len());
    for op in &push.ops {
        outcomes.push(receiving.one(op)?);
    }
    let refused = outcomes.iter().any(|o| !matches!(o, Outcome::Done { .. }));
    if push.atomic && refused {
        tx.db.execute_batch("ROLLBACK TO pack")?;
        for outcome in &mut outcomes {
            if matches!(outcome, Outcome::Done { .. }) {
                *outcome = Outcome::Skipped;
            }
        }
    }
    tx.db.execute_batch("RELEASE pack")?;

    let questions: Vec<Asked> = push
        .questions
        .iter()
        .map(|question| {
            // Whether the item's content came in the same pack, and whether it could go in.
            let sent = push
                .ops
                .iter()
                .zip(&outcomes)
                .find(|(op, _)| op.id == question.item && op.content.is_some())
                .map(|(_, outcome)| matches!(outcome, Outcome::Done { .. }));
            ask::ask(&receiving, question, sent)
        })
        .collect::<Result<_, _>>()?;

    let seq = epoch::seq(tx.db)?;
    if seq != before {
        tx.changed(|c| {
            c.workspaces.insert(workspace.into());
        });
    }
    let answer = Answer {
        seq,
        view: Access {
            db: tx.db,
            now: tx.now,
        }
        .view(who, workspace),
        ops: outcomes,
        questions,
    };
    tx.db
        .prepare_cached(
            "INSERT INTO push (workspace, account, id, team, answer, seq) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?
        .execute(params![
            workspace,
            who.account,
            push.id,
            team,
            serde_json::to_string(&answer)?,
            seq
        ])?;
    Ok(Received {
        answer,
        again: false,
    })
}

impl Receiving<'_, '_> {
    /// The client resends when it hears no answer, so the same pack ID gets exactly the earlier
    /// answer.
    fn answered(&self, id: &str) -> Result<Option<Answer>, Trouble> {
        let old: Option<String> = self
            .tx
            .db
            .prepare_cached(
                "SELECT answer FROM push WHERE workspace = ?1 AND account = ?2 AND id = ?3",
            )?
            .query_row([self.workspace, &self.who.account, id], |r| r.get(0))
            .optional()?;
        Ok(old.map(|text| serde_json::from_str(&text)).transpose()?)
    }

    fn one(&self, op: &Op) -> Result<Outcome, Trouble> {
        if fault(op).is_some() {
            return Ok(Outcome::Invalid);
        }
        let judged = Judged {
            db: self.tx.db,
            now: self.tx.now,
            who: self.who,
            workspace: self.workspace,
            failed: RefCell::new(None),
        };
        let verdict = judge(&judged, &judged, op);
        if let Some(failed) = judged.failed.into_inner() {
            return Err(failed);
        }
        match verdict {
            Ok(Verdict::Write { root }) => self.write(op, root),
            Ok(Verdict::Already(outcome)) | Err(outcome) => Ok(outcome),
        }
    }

    fn write(&self, op: &Op, root: String) -> Result<Outcome, Trouble> {
        let now = stored(self.tx.db, self.workspace, &op.id)?;
        let seq = epoch::next(self.tx.db)?;
        let blob = match (&op.content, &now) {
            (Some(content), _) => self.tx.blobs.put(self.tx, &serde_json::to_vec(content)?)?,
            (None, Some(now)) => now.blob.clone(),
            (None, None) => return Ok(Outcome::Stale),
        };
        let Some(place) = op
            .place
            .clone()
            .or_else(|| now.as_ref().map(|n| n.row.place.clone()))
        else {
            return Ok(Outcome::Stale);
        };
        let rev = |touched: bool, old: Option<i64>| match old {
            Some(old) if !touched => old,
            _ => seq,
        };
        let content_rev = rev(
            op.content.is_some() || op.delete,
            now.as_ref().map(|n| n.row.content_rev),
        );
        let place_rev = rev(
            op.place.is_some() || op.delete,
            now.as_ref().map(|n| n.row.place_rev),
        );
        // The kind travels with the content: a pack that only moves must not bring back the
        // sender's old kind.
        let kind = match &now {
            Some(now) if op.content.is_none() => now.row.kind.clone(),
            _ => op.kind.clone(),
        };
        let item = Stored {
            row: Row {
                kind,
                root: root.clone(),
                place,
                content_rev,
                place_rev,
                deleted: op.delete,
            },
            blob,
        };
        self.put(&op.id, &item, seq)?;
        if op.delete && root == op.id {
            self.note_removed(&op.id, &item)?;
        }
        if let Some(old) = now.map(|n| n.row.root).filter(|old| *old != root) {
            self.left(&op.id, &old, seq)?;
            self.move_inside(&op.id, &old, &root)?;
        }
        Ok(Outcome::Done {
            content_rev,
            place_rev,
        })
    }

    /// Writes the current row and adds a version to the history.
    fn put(&self, id: &str, item: &Stored, seq: i64) -> Result<(), Trouble> {
        let row = &item.row;
        self.tx
            .db
            .prepare_cached(
                "INSERT INTO item (workspace, id, team, owner, kind, root, parent, position, blob,
                                   content_rev, place_rev, seq, deleted, changed_by, changed_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?4, ?14)
                 ON CONFLICT (workspace, id) DO UPDATE SET kind = ?5, root = ?6, parent = ?7, position = ?8,
                     blob = ?9, content_rev = ?10, place_rev = ?11, seq = ?12, deleted = ?13,
                     changed_by = ?4, changed_at = ?14",
            )?
            .execute(params![
                self.workspace,
                id,
                self.team,
                self.who.account,
                row.kind,
                row.root,
                row.place.parent,
                row.place.order,
                item.blob,
                row.content_rev,
                row.place_rev,
                seq,
                row.deleted,
                self.tx.now
            ])?;
        self.tx
            .db
            .prepare_cached(
                "INSERT INTO item_version (workspace, seq, item, team, kind, root, parent, position, blob,
                                           content_rev, place_rev, deleted, changed_by, credential, at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            )?
            .execute(params![
                self.workspace,
                seq,
                id,
                self.team,
                row.kind,
                row.root,
                row.place.parent,
                row.place.order,
                item.blob,
                row.content_rev,
                row.place_rev,
                row.deleted,
                self.who.account,
                self.who.credential,
                self.tx.now
            ])?;
        Ok(())
    }

    /// The whole branch takes the outermost item of the folder just moved. Each item gets a new
    /// number, so those who can now see it receive it and those who no longer can learn to drop it.
    fn move_inside(&self, id: &str, old: &str, root: &str) -> Result<(), Trouble> {
        let mut pending = vec![id.to_owned()];
        while let Some(parent) = pending.pop() {
            let children: Vec<String> = self
                .tx
                .db
                .prepare_cached(
                    "SELECT id FROM item WHERE workspace = ?1 AND parent = ?2 AND deleted = 0",
                )?
                .query_map([self.workspace, &parent], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for child in children {
                let Some(mut item) = stored(self.tx.db, self.workspace, &child)? else {
                    continue;
                };
                item.row.root = root.into();
                let seq = epoch::next(self.tx.db)?;
                self.put(&child, &item, seq)?;
                self.left(&child, old, seq)?;
                pending.push(child);
            }
        }
        Ok(())
    }

    fn left(&self, id: &str, root: &str, seq: i64) -> Result<(), Trouble> {
        self.tx
            .db
            .prepare_cached(
                "INSERT OR REPLACE INTO item_left (workspace, item, root, seq) VALUES (?1, ?2, ?3, ?4)",
            )?
            .execute(params![self.workspace, id, root, seq])?;
        // Questions follow their item, so whoever just gained sight of the item must receive them
        // too.
        let asked: Vec<String> = self
            .tx
            .db
            .prepare_cached("SELECT id FROM question WHERE workspace = ?1 AND item = ?2")?
            .query_map([self.workspace, id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for question in asked {
            self.tx
                .db
                .prepare_cached("UPDATE question SET seq = ?3 WHERE workspace = ?1 AND id = ?2")?
                .execute(params![self.workspace, question, epoch::next(self.tx.db)?])?;
        }
        Ok(())
    }

    /// For edits the history already says who and when; deleting an outermost item additionally
    /// goes into the audit log.
    fn note_removed(&self, id: &str, item: &Stored) -> Result<(), Trouble> {
        let (content, _) = super::content(self.tx.db, self.tx.blobs, &item.blob)?;
        let entry = audit::Entry {
            team: Some(self.team),
            actor: Some(&self.who.account),
            credential: Some(&self.who.credential),
            act: "item.delete",
            place: &format!("workspace:{}", self.workspace),
            detail: json!({ "id": id, "kind": item.row.kind, "name": content.get("name") }),
            ..audit::Entry::default()
        };
        audit::write(self.tx.db, self.tx.now, &entry)
    }
}

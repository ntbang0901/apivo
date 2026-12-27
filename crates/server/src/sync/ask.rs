use rusqlite::{OptionalExtension, params};
use s1post_access::{Access, Denied, On, need};
use s1post_wire::{Asked, Question, holds_secret};

use super::{push::Receiving, stored};
use crate::{data::epoch, door::error::Trouble};

/// Số phận một câu hỏi đi trong gói. `sent`: nội dung của phần tử có đi cùng gói không, và có vào
/// được không.
pub(super) fn ask(
    receiving: &Receiving,
    question: &Question,
    sent: Option<bool>,
) -> Result<Asked, Trouble> {
    let db = receiving.tx.db;
    let workspace = receiving.workspace;
    if question.id.is_empty() || question.id.len() > 100 {
        return Ok(Asked::Refused);
    }
    // Ai không sửa được phần tử thì cũng không được ghi chữ vào câu hỏi của nó.
    let Some(item) = stored(db, workspace, &question.item)? else {
        return Ok(Asked::Refused);
    };
    let access = Access {
        db,
        now: receiving.tx.now,
    };
    let on = On::Item(workspace, &item.row.root);
    match access.check::<need::Edit>(receiving.who, on) {
        Ok(_) => {}
        Err(Denied::Broken(error)) => return Err(Trouble::Internal(error)),
        Err(_) => return Ok(Asked::Refused),
    }
    if holds_secret(&question.mine) || holds_secret(&question.theirs) {
        return Ok(Asked::Refused);
    }
    if sent == Some(false) {
        // Câu hỏi nói về bản đã ghép. Bản đó chưa lên mà người khác trả lời trước thì lúc nó lên, câu
        // trả lời bị đè mà không ai biết.
        return Ok(Asked::Later);
    }
    // Trả lời trên nội dung cũ thì chưa tính: máy khác vừa đẩy bản của họ lên, chữ người này chọn giữ
    // có thể không còn.
    let settled = question.settled
        && (sent.is_some() || item.row.deleted || item.row.content_rev == question.on);
    let known: Option<(String, bool)> = db
        .prepare_cached(
            "SELECT item, settled_at IS NOT NULL FROM question WHERE workspace = ?1 AND id = ?2",
        )?
        .query_row([workspace, &question.id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    // Quyền vừa hỏi là của phần tử ghi trong gói, nên câu hỏi phải đúng là của phần tử đó.
    if known.as_ref().is_some_and(|(of, _)| *of != question.item) {
        return Ok(Asked::Refused);
    }
    let known = known.map(|(_, settled)| settled);
    let by = settled.then_some(&receiving.who.account);
    let at = settled.then_some(receiving.tx.now);
    if known.is_some_and(|known| known != settled) {
        db.prepare_cached(
            "UPDATE question SET settled_by = ?3, settled_at = ?4, seq = ?5 WHERE workspace = ?1 AND id = ?2",
        )?
        .execute(params![workspace, question.id, by, at, epoch::next(db)?])?;
    }
    if known.is_none() && !settled {
        db.prepare_cached(
            "INSERT INTO question (workspace, id, team, owner, item, fields, mine, theirs, seq)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?
        .execute(params![
            workspace,
            question.id,
            receiving.team,
            receiving.who.account,
            question.item,
            serde_json::to_string(&question.fields)?,
            serde_json::to_string(&question.mine)?,
            serde_json::to_string(&question.theirs)?,
            epoch::next(db)?,
        ])?;
    }
    Ok(if settled == question.settled {
        Asked::Done
    } else {
        Asked::Open
    })
}

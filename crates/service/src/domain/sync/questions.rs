//! Chỗ hai máy sửa cùng một thứ: xem hai bản, chọn, và hoàn tác lần chọn.

use std::collections::VecDeque;

use s1post_store::{content_from_yaml, content_yaml, new_id};
use s1post_sync::{Asking, Disk, Node, Snapshot, Trouble};
use s1post_wire::{Content, Question};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    session::lock,
    state::publish,
    view::{current, linked},
};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{compare::cover_value, remote::CLIENT},
    route::Route,
};

/// Số lần chọn còn hoàn tác được.
const UNDOS: usize = 20;

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("sync.questions", questions),
        Route::new("sync.answer", answer),
        Route::new("sync.undoAnswer", undo_answer),
    ]
}

/// Đủ để trả lại như trước lần chọn.
pub(crate) struct Undo {
    id: String,
    item: String,
    before: Content,
    asking: Asking,
    /// Phần tử đã tạo ra khi giữ cả hai.
    added: Option<String>,
}

#[derive(Deserialize, TS)]
struct Shown {
    /// Hiện cả giá trị bí mật gõ thẳng vào.
    reveal: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "who", rename_all = "camelCase")]
enum Who {
    You,
    Person {
        name: String,
    },
    /// Máy này từng giữ bản đó, ai viết thì không biết.
    Had,
    Unknown,
}

/// Một trong hai bản của câu hỏi.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Mine,
    Theirs,
}

fn has(content: &Content, question: &Question, side: Side) -> bool {
    let version = match side {
        Side::Mine => &question.mine,
        Side::Theirs => &question.theirs,
    };
    question
        .fields
        .iter()
        .all(|field| content.get(field) == version.get(field))
}

fn writer(asking: &Asking, side: Side) -> Who {
    let named = if asking.by_theirs {
        Side::Theirs
    } else {
        Side::Mine
    };
    if side == named {
        if asking.by.is_empty() {
            return Who::Unknown;
        }
        return Who::Person {
            name: asking.by.clone(),
        };
    }
    match (asking.by_theirs, asking.had) {
        (true, _) => Who::You,
        (false, true) => Who::Had,
        (false, false) => Who::Unknown,
    }
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct QuestionView {
    id: String,
    item: String,
    kind: String,
    name: String,
    /// Những phần hai bên sửa khác nhau.
    fields: Vec<String>,
    /// Người ở phía bên kia chỗ đụng. Trống khi không biết.
    by: String,
    /// Ai viết bản đang dùng và ai viết bản kia, theo những gì máy này biết.
    current_by: Who,
    other_by: Who,
    /// Lúc file của bản đang dùng được ghi lần cuối ở máy này, mili giây.
    #[ts(type = "number | null")]
    current_at: Option<i64>,
    /// Lúc máy này nghe tới chỗ đụng.
    #[ts(type = "number")]
    at: i64,
    /// Bản đang nằm trong file, dạng YAML.
    current: String,
    /// Bản đang dùng với những phần đụng nhau thay bằng của bên kia.
    other: String,
    /// Có giá trị đang bị che.
    hidden: bool,
}

/// Bên của câu hỏi khác với bản đang dùng.
fn other_side(current: &Content, question: &Question) -> Side {
    if has(current, question, Side::Theirs) && !has(current, question, Side::Mine) {
        Side::Mine
    } else {
        Side::Theirs
    }
}

/// Bản kia: những phần đụng nhau lấy từ bên khác với bản đang dùng.
fn other_of(current: &Content, question: &Question) -> Content {
    let pick = match other_side(current, question) {
        Side::Mine => &question.mine,
        Side::Theirs => &question.theirs,
    };
    if question.fields.iter().any(|field| field == "kind") {
        return pick.clone();
    }
    let mut other = current.clone();
    for field in &question.fields {
        match pick.get(field) {
            Some(value) => drop(other.insert(field.clone(), value.clone())),
            None => drop(other.shift_remove(field)),
        }
    }
    other
}

/// Nội dung đã che những giá trị trông như bí mật gõ thẳng vào.
fn covered(content: &Content) -> Content {
    let mut value = Value::Object(content.clone());
    cover_value(&mut value);
    match value {
        Value::Object(map) => map,
        _ => content.clone(),
    }
}

fn name_of(content: &Content) -> String {
    let name = content.get("name").and_then(Value::as_str);
    name.unwrap_or_default().to_owned()
}

async fn questions(ctx: Ctx, params: Shown) -> Result<Vec<QuestionView>, ApiError> {
    let (space, session) = linked(&ctx)?;
    let reveal = params.reveal;
    session
        .with_engine(&ctx.app, &space, move |engine, disk| {
            let local = disk.snapshot()?;
            let open = engine
                .state()
                .questions
                .values()
                .filter(|asking| !asking.question.settled);
            let mut list = vec![];
            for asking in open {
                let question = &asking.question;
                // Phần tử đang hỏng hay đã rời máy này thì chưa chọn được gì.
                let Some(node) = local.get(&question.item).filter(|node| !node.broken) else {
                    continue;
                };
                let other = other_of(&node.content, question);
                let (shown, shown_other) = if reveal {
                    (node.content.clone(), other.clone())
                } else {
                    (covered(&node.content), covered(&other))
                };
                let yaml = |content: &Content| content_yaml(content).map_err(failed);
                let side = other_side(&node.content, question);
                let current_by = [Side::Mine, Side::Theirs]
                    .into_iter()
                    .find(|side| has(&node.content, question, *side))
                    .map_or(Who::Unknown, |side| writer(asking, side));
                list.push(QuestionView {
                    current_by,
                    other_by: writer(asking, side),
                    current_at: disk.changed_at(&question.item),
                    id: question.id.clone(),
                    item: question.item.clone(),
                    kind: node.kind.clone(),
                    name: name_of(&node.content),
                    fields: question.fields.clone(),
                    by: asking.by.clone(),
                    at: asking.at,
                    hidden: shown != node.content || shown_other != other,
                    current: yaml(&shown)?,
                    other: yaml(&shown_other)?,
                });
            }
            list.sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
            Ok(list)
        })
        .await
}

fn failed(error: s1post_store::StoreError) -> Trouble {
    match error {
        s1post_store::StoreError::Conflict { .. } => Trouble::Changed,
        error => Trouble::Failed(error.to_string()),
    }
}

#[derive(Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
enum AnswerWith {
    /// Giữ bản đang dùng.
    Mine,
    /// Lấy bản kia cho những phần đụng nhau.
    Theirs,
    /// Bản người dùng tự ghép.
    Merged,
    /// Giữ bản đang dùng, lưu bản kia thành phần tử mới.
    Both,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct Answering {
    question: String,
    take: AnswerWith,
    /// YAML người dùng tự ghép, khi `take` là `merged`.
    text: Option<String>,
}

#[derive(Serialize, TS)]
struct Answered {
    /// Đưa lại cho `sync.undoAnswer`.
    undo: String,
    /// Phần tử vừa tạo khi giữ cả hai.
    added: Option<String>,
}

fn gone() -> Trouble {
    Trouble::Failed("chỗ cần chọn này không còn nữa, có thể máy khác vừa chọn xong".into())
}

/// Chỉ những mục tự đứng được mới giữ thêm một bản: chép folder thì mất mọi thứ bên trong.
fn copyable(kind: &str) -> bool {
    matches!(kind, "request" | "websocket" | "environment")
}

/// Phần tử chứa bản kia, đứng ngay sau bản đang dùng. `by` trống khi không biết ai viết nó.
fn beside(node: &Node, other: Content, by: &str) -> Node {
    let mut content = other;
    let name = name_of(&content);
    let owner = if by.is_empty() {
        "bản kia".to_owned()
    } else {
        format!("bản của {by}")
    };
    content.insert("name".into(), format!("{name} ({owner})").into());
    let mut place = node.place.clone();
    place.order = place.order.saturating_add(1);
    Node {
        kind: node.kind.clone(),
        place,
        content,
        broken: false,
    }
}

async fn answer(ctx: Ctx, params: Answering) -> Result<Answered, ApiError> {
    let (space, session) = linked(&ctx)?;
    // Tên bản chép nằm trong file chung, nên "bạn" phải thành tên đăng nhập của người bấm.
    let me = signed_in_name(&ctx, &space.id)?;
    let Answering {
        question,
        take,
        text,
    } = params;
    let undo = session
        .with_engine(&ctx.app, &space, move |engine, disk| {
            let asking = engine.state().questions.get(&question);
            let asking = asking
                .filter(|asking| !asking.question.settled)
                .cloned()
                .ok_or_else(gone)?;
            let local: Snapshot = disk.snapshot()?;
            let item = asking.question.item.clone();
            let node = local
                .get(&item)
                .filter(|node| !node.broken)
                .ok_or_else(gone)?;
            let other = other_of(&node.content, &asking.question);
            let chosen = match take {
                AnswerWith::Mine | AnswerWith::Both => None,
                AnswerWith::Theirs => Some(other.clone()),
                AnswerWith::Merged => {
                    let text = text.unwrap_or_default();
                    Some(content_from_yaml(&node.kind, &text).map_err(failed)?)
                }
            };
            let mut added = None;
            if matches!(take, AnswerWith::Both) {
                if !copyable(&node.kind) {
                    return Err(Trouble::Failed(
                        "chỉ giữ được cả hai bản với request và environment".into(),
                    ));
                }
                let by = match writer(&asking, other_side(&node.content, &asking.question)) {
                    Who::Person { name } => name,
                    Who::You => me,
                    Who::Had | Who::Unknown => String::new(),
                };
                let id = new_id();
                disk.put(&id, &beside(node, other, &by))?;
                added = Some(id);
            }
            if let Some(content) = chosen.filter(|content| *content != node.content) {
                let kind = content.get("kind").and_then(Value::as_str);
                let next = Node {
                    kind: kind.unwrap_or(&node.kind).to_owned(),
                    content,
                    ..node.clone()
                };
                disk.put(&item, &next)?;
            }
            disk.settle()?;
            engine.answer(disk, &question)?;
            Ok(Undo {
                id: new_id(),
                before: node.content.clone(),
                item,
                asking,
                added,
            })
        })
        .await?;
    let answered = Answered {
        undo: undo.id.clone(),
        added: undo.added.clone(),
    };
    remember(&mut lock(&session.undo), undo);
    session.wake.notify_one();
    publish(&ctx.app, &space, &session);
    Ok(answered)
}

fn signed_in_name(ctx: &Ctx, workspace: &str) -> Result<String, ApiError> {
    let link = ctx.db().sync_link(workspace)?;
    let sessions = ctx.db().sessions(CLIENT)?;
    let found = sessions
        .into_iter()
        .find(|one| link.as_ref().is_some_and(|link| link.remote == one.remote));
    Ok(found.map(|one| one.name).unwrap_or_default())
}

fn remember(list: &mut VecDeque<Undo>, undo: Undo) {
    list.push_back(undo);
    while list.len() > UNDOS {
        list.pop_front();
    }
}

#[derive(Deserialize, TS)]
struct UndoId {
    undo: String,
}

async fn undo_answer(ctx: Ctx, params: UndoId) -> Result<(), ApiError> {
    let (space, session) = linked(&ctx)?;
    let undo = {
        let mut list = lock(&session.undo);
        let at = list.iter().position(|undo| undo.id == params.undo);
        at.and_then(|at| list.remove(at))
    };
    let undo = undo.ok_or_else(|| ApiError::refused("không còn hoàn tác được lần chọn này"))?;
    session
        .with_engine(&ctx.app, &space, move |engine, disk| {
            let local = disk.snapshot()?;
            if let Some(added) = &undo.added
                && local.contains_key(added)
            {
                disk.throw_own(added)?;
            }
            let node = local
                .get(&undo.item)
                .filter(|node| !node.broken)
                .ok_or_else(gone)?;
            if node.content != undo.before {
                let kind = undo.before.get("kind").and_then(Value::as_str);
                let back = Node {
                    kind: kind.unwrap_or(&node.kind).to_owned(),
                    content: undo.before.clone(),
                    ..node.clone()
                };
                disk.put(&undo.item, &back)?;
            }
            disk.settle()?;
            engine.reopen(disk, undo.asking)
        })
        .await?;
    session.wake.notify_one();
    publish(&ctx.app, &space, &session);
    current(&ctx).map(drop)
}

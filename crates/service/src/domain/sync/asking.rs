//! Chỗ hai máy sửa cùng một thứ: hai bản, và từng chỗ khác nhau giữa chúng.

use s1post_store::content_yaml;
use s1post_sync::{Disk, Node, Trouble};
use s1post_wire::{Content, Question};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    sides::{Side, Who, has, other_of, other_side, writer},
    spots::{SpotView, mixed, spots},
    view::linked,
};
use crate::{ApiError, ctx::Ctx, domain::compare::cover_value, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("sync.questions", questions),
        Route::new("sync.mixed", preview),
    ]
}

#[derive(Deserialize, TS)]
struct Shown {
    /// Hiện cả giá trị bí mật gõ thẳng vào.
    reveal: bool,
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
    /// Có giá trị bị che nếu không xin hiện. Đang hiện thì vẫn đúng, để còn che lại được.
    hidden: bool,
    /// Từng chỗ hai bản khác nhau, theo thứ tự trong file.
    spots: Vec<SpotView>,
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

pub(super) fn name_of(content: &Content) -> String {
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
                let (safe, safe_other) = (covered(&node.content), covered(&other));
                let hidden = safe != node.content || safe_other != other;
                let (shown, shown_other) = if reveal {
                    (node.content.clone(), other.clone())
                } else {
                    (safe, safe_other)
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
                    spots: spots((&node.content, &other), (&shown, &shown_other), question),
                    by: asking.by.clone(),
                    at: asking.at,
                    hidden,
                    current: yaml(&shown)?,
                    other: yaml(&shown_other)?,
                });
            }
            list.sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
            Ok(list)
        })
        .await
}

#[derive(Deserialize, TS)]
struct Mixing {
    question: String,
    /// Khóa của những chỗ lấy của bản kia.
    other: Vec<String>,
    /// Hiện cả giá trị bí mật gõ thẳng vào.
    reveal: bool,
}

#[derive(Serialize, TS)]
struct Mixed {
    /// Phần tử sẽ thành như thế này, dạng YAML.
    text: String,
}

/// Bản sẽ có khi chọn như vậy, để xem trước. Không ghi gì.
async fn preview(ctx: Ctx, params: Mixing) -> Result<Mixed, ApiError> {
    let (space, session) = linked(&ctx)?;
    session
        .with_engine(&ctx.app, &space, move |engine, disk| {
            let asking = engine.state().questions.get(&params.question);
            let question = &asking
                .filter(|asking| !asking.question.settled)
                .ok_or_else(gone)?
                .question;
            let local = disk.snapshot()?;
            let node = local.get(&question.item).filter(|node| !node.broken);
            let content = mixture(node.ok_or_else(gone)?, question, &params.other)?;
            let shown = if params.reveal {
                content
            } else {
                covered(&content)
            };
            Ok(Mixed {
                text: content_yaml(&shown).map_err(failed)?,
            })
        })
        .await
}

pub(super) fn gone() -> Trouble {
    Trouble::Failed(
        "this conflict is gone, it may have just been resolved on another machine".into(),
    )
}

/// Bản đang dùng với những chỗ trong `taken` lấy của bản kia.
pub(super) fn mixture(
    node: &Node,
    question: &Question,
    taken: &[String],
) -> Result<Content, Trouble> {
    let other = other_of(&node.content, question);
    mixed(&node.content, &other, question, taken).ok_or_else(|| {
        Trouble::Failed(
            "this item changed again in the meantime, so nothing was overwritten. Review the \
             conflict again to see the latest version"
                .into(),
        )
    })
}

pub(super) fn failed(error: s1post_store::StoreError) -> Trouble {
    match error {
        s1post_store::StoreError::Conflict { .. } => Trouble::Changed,
        error => Trouble::Failed(error.to_string()),
    }
}

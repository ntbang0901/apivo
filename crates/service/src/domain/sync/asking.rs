//! Where two machines edited the same thing: both versions and each difference.

use apivo_store::content_yaml;
use apivo_sync::{Disk, Node, Trouble};
use apivo_wire::{Content, Question};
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
    /// Also shows typed secrets.
    reveal: bool,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct QuestionView {
    id: String,
    item: String,
    kind: String,
    name: String,
    /// Parts both sides edited differently.
    fields: Vec<String>,
    /// Who is on the other side of the conflict. Empty when unknown.
    by: String,
    /// Who wrote the version in use and the other, as far as this machine knows.
    current_by: Who,
    other_by: Who,
    /// When the file in use was last written on this machine, milliseconds.
    #[ts(type = "number | null")]
    current_at: Option<i64>,
    /// When this machine heard of the conflict.
    #[ts(type = "number")]
    at: i64,
    /// The version in the file, as YAML.
    current: String,
    /// The version in use with conflicting parts replaced by the other side's.
    other: String,
    /// Values are masked unless asked to reveal. Stays right while revealing, so they can be masked
    /// again.
    hidden: bool,
    /// Each place the versions differ, in file order.
    spots: Vec<SpotView>,
}

/// Content with typed secret-looking values masked.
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

/// The open conflicts as an agent reads them. Not a route an agent is let into, so that no
/// argument of its own can ask for the secrets.
pub(crate) async fn covered_questions(ctx: Ctx) -> Result<Value, ApiError> {
    let found = questions(ctx, Shown { reveal: false }).await?;
    serde_json::to_value(found).map_err(|error| ApiError::refused(error.to_string()))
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
                // A broken item, or one that left this machine, cannot be chosen yet.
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
    /// Keys of places taken from the other version.
    other: Vec<String>,
    /// Also shows typed secrets.
    reveal: bool,
}

#[derive(Serialize, TS)]
struct Mixed {
    /// What the item will become, as YAML.
    text: String,
}

/// The result of that choice, for preview. Writes nothing.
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
        "this conflict is gone; it may have just been resolved on another machine".into(),
    )
}

/// The version in use with the places in `taken` from the other.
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

pub(super) fn failed(error: apivo_store::StoreError) -> Trouble {
    match error {
        apivo_store::StoreError::Conflict { .. } => Trouble::Changed,
        error => Trouble::Failed(error.to_string()),
    }
}

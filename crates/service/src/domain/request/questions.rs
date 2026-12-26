//! Câu phải hỏi trước khi gửi, từ những biến dạng `{{?Mã OTP}}`.

use s1post_dynamic::expression::Question;
use s1post_runner::{FileAccess, RunOptions, Selection};
use s1post_store::{Doc, collection_to_model};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Compose, plan::Plan};
use crate::{ApiError, ctx::Ctx, values::Layer};

#[derive(Clone, Debug, Serialize, TS)]
pub(super) struct Asked {
    name: String,
    /// Giá trị điền sẵn.
    default: Option<String>,
    /// Chỉ chọn một trong số này. Trống là gõ gì cũng được.
    options: Vec<String>,
    /// Không hiện chữ đang gõ và không nhớ cho lần sau.
    masked: bool,
}

impl From<Question> for Asked {
    fn from(question: Question) -> Self {
        Self {
            name: question.name,
            default: question.default,
            options: question.options,
            masked: question.masked,
        }
    }
}

pub(super) async fn questions(ctx: Ctx, params: Compose) -> Result<Vec<Asked>, ApiError> {
    let plan = Plan::new(&ctx, &params).await?;
    Ok(of(&ctx, &plan)?.into_iter().map(Asked::from).collect())
}

pub(super) fn of(ctx: &Ctx, plan: &Plan) -> Result<Vec<Question>, ApiError> {
    let options = plan.options(&ctx.app.settings());
    let files = FileAccess::new(&ctx.space()?.root);
    Ok(s1post_runner::questions(
        &plan.collection,
        &options,
        &files,
    )?)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct RunQuestions {
    /// Các request, folder hoặc collection sẽ chạy, cùng nằm trong một collection.
    items: Vec<String>,
    environment: Option<String>,
}

/// Như trên cho cả một lần chạy nhiều request: mỗi câu chỉ hỏi một lần lúc bắt đầu.
pub(super) async fn questions_of_run(
    ctx: Ctx,
    params: RunQuestions,
) -> Result<Vec<Asked>, ApiError> {
    let RunQuestions { items, environment } = params;
    let Some(first) = items.first().cloned() else {
        return Ok(vec![]);
    };
    let (tree, environments, globals) = ctx
        .files(move |files| {
            let root = files.lineage(&first).last().map(|entry| entry.id.clone());
            let environments = environment.map(|id| Layer::environments(files, &id));
            Ok((
                files.tree(&root.unwrap_or(first))?,
                environments.unwrap_or_default(),
                Layer::globals(files),
            ))
        })
        .await?;
    let mut collection = collection_to_model(&tree);
    if let Doc::Collection(doc) = tree.doc.as_ref() {
        let layer = Layer {
            id: tree.id.clone(),
            name: doc.name.clone(),
            variables: doc.variables.clone(),
        };
        collection.variables = ctx.stack(&[layer])?.values;
    }
    let everything = items.contains(&tree.id);
    let options = RunOptions {
        environment: ctx.stack(&environments)?,
        globals: ctx.stack(&[globals])?,
        selection: if everything {
            Selection::All
        } else {
            Selection::Only(items)
        },
        ..RunOptions::default()
    };
    let files = FileAccess::new(&ctx.space()?.root);
    let found = s1post_runner::questions(&collection, &options, &files)?;
    Ok(found.into_iter().map(Asked::from).collect())
}

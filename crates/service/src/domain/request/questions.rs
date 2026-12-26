//! Câu phải hỏi trước khi gửi, từ những biến dạng `{{?Mã OTP}}`.

use s1post_dynamic::expression::Question;
use s1post_runner::FileAccess;
use serde::Serialize;
use ts_rs::TS;

use super::{Outgoing, plan::Plan};
use crate::{ApiError, ctx::Ctx};

#[derive(Clone, Debug, Serialize, TS)]
pub(crate) struct Asked {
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

pub(super) async fn questions(ctx: Ctx, params: Outgoing) -> Result<Vec<Asked>, ApiError> {
    let plan = Plan::of(&ctx, params.doc, &params.place).await?;
    Ok(of(&ctx, &plan)?.into_iter().map(Asked::from).collect())
}

pub(super) fn of(ctx: &Ctx, plan: &Plan) -> Result<Vec<Question>, ApiError> {
    let options = plan.options(ctx);
    let files = FileAccess::new(&ctx.space()?.root);
    Ok(s1post_runner::questions(
        &plan.collection,
        &options,
        &files,
    )?)
}

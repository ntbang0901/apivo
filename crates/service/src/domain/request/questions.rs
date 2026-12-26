//! Câu phải hỏi trước khi gửi, từ những biến dạng `{{?Mã OTP}}`.

use s1post_dynamic::expression::Question;
use s1post_runner::{FileAccess, RunOptions};
use s1post_store::Doc;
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
    // Mục gRPC phải giữ đúng loại thì engine mới thấy câu hỏi nằm trong các tin của nó.
    let plan = match params.doc {
        doc @ Doc::Grpc(_) => Plan::keeping(&ctx, doc, &params.place).await?,
        doc => Plan::of(&ctx, doc, &params.place).await?,
    };
    let mut options = plan.options(&ctx);
    options.asks_calls = true;
    let found = ask(&ctx, &plan, &options)?;
    Ok(found.into_iter().map(Asked::from).collect())
}

pub(super) fn of(ctx: &Ctx, plan: &Plan) -> Result<Vec<Question>, ApiError> {
    ask(ctx, plan, &plan.options(ctx))
}

fn ask(ctx: &Ctx, plan: &Plan, options: &RunOptions) -> Result<Vec<Question>, ApiError> {
    let files = FileAccess::new(&ctx.space()?.root);
    Ok(s1post_runner::questions(&plan.collection, options, &files)?)
}

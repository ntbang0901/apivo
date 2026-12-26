//! Câu phải hỏi trước khi gửi, từ những biến dạng `{{?Mã OTP}}`.

use s1post_dynamic::expression::Question;
use s1post_runner::FileAccess;
use s1post_store::{BodyDoc, BodyKind, Doc};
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

/// Với WebSocket thì tin đang gửi cũng được hỏi, như body của request.
pub(super) async fn questions(ctx: Ctx, params: Outgoing) -> Result<Vec<Asked>, ApiError> {
    let plan = Plan::of(&ctx, with_message(params.doc), &params.place).await?;
    Ok(of(&ctx, &plan)?.into_iter().map(Asked::from).collect())
}

fn with_message(doc: Doc) -> Doc {
    let Doc::WebSocket(socket) = &doc else {
        return doc;
    };
    let text = socket.message.text.clone();
    let Some(mut request) = doc.as_request() else {
        return doc;
    };
    request.body = BodyDoc {
        kind: BodyKind::Text,
        text,
        ..BodyDoc::default()
    };
    Doc::Request(Box::new(request))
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

//! Câu phải hỏi trước khi gửi, từ những biến dạng `{{?Mã OTP}}`.

use s1post_core::Auth;
use s1post_dynamic::expression::Question;
use s1post_local::now;
use s1post_model::Collection;
use s1post_runner::{Ahead, FileAccess, Outside, RunOptions, TokenInfo, TokenStore, ahead};
use s1post_store::{BodyDoc, BodyKind, Doc};
use serde::Serialize;
use ts_rs::TS;

use super::{Outgoing, plan::Plan};
use crate::{ApiError, ctx::Ctx, domain::token::SpaceTokens};

#[derive(Clone, Debug, Serialize, TS)]
pub struct Asked {
    pub name: String,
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
    // Mục gRPC phải giữ đúng loại thì engine mới thấy câu hỏi nằm trong các tin của nó.
    let plan = match params.doc {
        doc @ Doc::Grpc(_) => Plan::keeping(&ctx, doc, &params.place).await?,
        doc => Plan::of(&ctx, with_message(doc), &params.place).await?,
    };
    let mut options = plan.options(&ctx);
    options.asks_calls = true;
    let found = wanted(&ctx, &plan.collection, options)?;
    Ok(found.into_iter().map(Asked::from).collect())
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
    wanted(ctx, &plan.collection, plan.options(ctx))
}

/// Câu hỏi của những request sẽ chạy trong `collection` và những request cùng collection mà engine tự gửi
/// kèm giữa chừng, vì lúc đó nó không dừng lại hỏi được. Đã có token dùng được thì không phải đăng nhập
/// nên không hỏi. Request ở collection khác thì hỏi lúc gửi.
pub(crate) fn wanted(
    ctx: &Ctx,
    collection: &Collection,
    options: RunOptions,
) -> Result<Vec<Question>, ApiError> {
    Ok(beforehand(ctx, collection, options)?.questions)
}

/// Mọi điều biết được về một lần chạy khi chưa gửi gì.
pub(crate) fn beforehand(
    ctx: &Ctx,
    collection: &Collection,
    options: RunOptions,
) -> Result<Ahead, ApiError> {
    let space = ctx.space()?;
    let is_logged_in = logged_in(ctx, &options)?;
    let outside = Outside {
        files: &FileAccess::new(&space.root),
        is_logged_in: &is_logged_in,
        find: &|_| None,
        has_answer: &|_, _| false,
    };
    Ok(ahead(collection, &options, &outside)?)
}

/// Đã có token dùng được cho xác thực này chưa, nên không phải gửi request đăng nhập của nó.
pub(super) fn logged_in(
    ctx: &Ctx,
    options: &RunOptions,
) -> Result<impl Fn(&Auth) -> bool + Send + 'static, ApiError> {
    let tokens = SpaceTokens::new(&ctx.app, &ctx.space()?.id);
    let environment = options.environment.clone();
    Ok(move |auth: &Auth| {
        let info = TokenInfo::of_login(auth, "", &environment);
        // Đọc không được thì coi như chưa có: hỏi thừa một câu còn hơn hỏng giữa chừng.
        let token = info.ok().and_then(|info| tokens.load(&info.key).ok()?);
        token.is_some_and(|token| token.is_fresh(false, now()))
    })
}

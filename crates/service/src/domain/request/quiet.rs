use std::{future::Future, sync::Arc};

use s1post_runner::{ItemInfo, ItemReport};
use s1post_store::{Doc, new_id};

use super::{Compose, plan::Plan, questions, recorder::Recorder};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::console::{ConsoleBody, Level},
};

tokio::task_local! {
    /// Những request đang chờ nhau trong lượt gửi này.
    static WAITING: Vec<String>;
}

/// Chạy một request đã lưu vì việc khác cần kết quả của nó: script vẫn chạy, biến vẫn được giữ lại, và
/// mọi thứ hiện ở console. Không vào lịch sử và không đổi khung response đang mở.
pub(crate) async fn send_quietly(
    ctx: &Ctx,
    request: &str,
    environment: Option<&str>,
) -> Result<Arc<ItemReport>, ApiError> {
    let waiting = WAITING.try_with(Clone::clone).unwrap_or_default();
    if waiting.iter().any(|id| id == request) {
        return Err(ApiError::refused(
            "các request này cần response của nhau, nên không request nào gửi được trước",
        ));
    }
    let chain = [waiting, vec![request.to_owned()]].concat();
    let work: std::pin::Pin<Box<dyn Future<Output = _> + Send>> =
        Box::pin(run(ctx, request, environment));
    WAITING.scope(chain, work).await
}

async fn run(
    ctx: &Ctx,
    request: &str,
    environment: Option<&str>,
) -> Result<Arc<ItemReport>, ApiError> {
    let id = request.to_owned();
    let doc = ctx
        .files(move |files| Ok(files.get(&id)?.doc.clone()))
        .await?;
    let Doc::Request(doc) = doc.as_ref() else {
        return Err(ApiError::invalid("chỉ gửi được một request"));
    };
    let name = doc.name.clone();
    let compose = Compose {
        doc: doc.as_ref().clone(),
        item: Some(request.to_owned()),
        environment: environment.map(str::to_owned),
        ..Compose::default()
    };
    let plan = Plan::new(ctx, &compose).await?;
    let asked = questions::of(ctx, &plan)?;
    let unanswered = asked.iter().filter(|question| question.default.is_none());
    let unanswered: Vec<_> = unanswered.map(|question| question.name.as_str()).collect();
    if !unanswered.is_empty() {
        return Err(ApiError::refused(format!(
            "{name} hỏi {} lúc gửi, nên phải tự mở nó ra gửi một lần",
            unanswered.join(", ")
        )));
    }
    let space = ctx.space()?;
    let send = new_id();
    let about = ItemInfo {
        id: request.to_owned(),
        name,
        parents: vec![],
        index: 0,
    };
    let why = "App tự gửi request này vì việc khác đang cần kết quả của nó.";
    let line = ConsoleBody::Log {
        level: Level::Info,
        values: vec![why.into()],
        masked: None,
    };
    ctx.app.console().write(ctx, &send, Some(&about), line);
    let recorder = Arc::new(Recorder::new(ctx.clone(), Some(send), &plan));
    let runner = space.runner(&ctx.app)?;
    let outcome = runner
        .run(&plan.collection, plan.running(ctx), recorder.clone())
        .await?;
    plan.absorb(ctx, &outcome)?;
    space.save_cookies(&ctx.app)?;
    recorder
        .answer()
        .ok_or_else(|| ApiError::internal("request chạy xong mà không có kết quả"))
}

//! Gửi một request đã lưu để lấy kết quả của nó cho việc khác. Console vẫn ghi, còn lịch sử và response
//! đang mở thì không đổi.

use std::{fmt, sync::Arc};

use s1post_runner::{ItemReport, RunOptions, SavedRequests, async_trait};
use s1post_store::{Doc, RequestDoc, new_id};

use super::{Compose, plan::Plan, recorder::Recorder};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::console::{ConsoleBody, Level},
};

pub(crate) async fn send_quietly(
    ctx: &Ctx,
    request: &str,
    environment: Option<&str>,
) -> Result<Arc<ItemReport>, ApiError> {
    send_in_chain(ctx, request, environment, vec![]).await
}

/// `chain` là các request đang chờ request này.
async fn send_in_chain(
    ctx: &Ctx,
    request: &str,
    environment: Option<&str>,
    chain: Vec<String>,
) -> Result<Arc<ItemReport>, ApiError> {
    let id = request.to_owned();
    let doc: Option<RequestDoc> = ctx
        .files(move |files| {
            let entry = files.get(&id).ok();
            Ok(entry.and_then(|entry| match entry.doc.as_ref() {
                Doc::Request(doc) => Some(doc.as_ref().clone()),
                _ => None,
            }))
        })
        .await?;
    let doc = doc.ok_or_else(|| ApiError::not_found("request này không còn trong workspace"))?;
    let compose = Compose {
        doc,
        item: Some(request.to_owned()),
        parent: None,
        environment: environment.map(str::to_owned),
        draft: None,
    };
    let plan = Plan::new(ctx, &compose).await?;
    let send = new_id();
    let why = format!(
        "App gửi \"{}\" vì request khác cần kết quả của nó",
        plan.name
    );
    let line = ConsoleBody::Log {
        level: Level::Info,
        values: vec![why.into()],
        masked: None,
    };
    ctx.app.console().write(ctx, &send, None, line);
    let recorder = Arc::new(Recorder::new(ctx.clone(), Some(send), &plan));
    let options = RunOptions {
        logins: chain,
        ..plan.options(&ctx.app.settings())
    };
    let space = ctx.space()?;
    let runner = space.runner(&ctx.app)?;
    let outcome = runner
        .run(&plan.collection, options, recorder.clone())
        .await?;
    plan.absorb(ctx, &outcome)?;
    space.save_cookies(&ctx.app)?;
    recorder
        .answer()
        .ok_or_else(|| ApiError::internal("request không cho kết quả nào"))
}

/// Cho engine tìm request đăng nhập nằm ngoài collection đang chạy.
pub(crate) fn saved_requests(ctx: &Ctx, environment: Option<&str>) -> Arc<dyn SavedRequests> {
    Arc::new(Workspace {
        ctx: ctx.clone(),
        environment: environment.map(str::to_owned),
    })
}

struct Workspace {
    ctx: Ctx,
    environment: Option<String>,
}

impl fmt::Debug for Workspace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Workspace")
            .field("environment", &self.environment)
            .finish_non_exhaustive()
    }
}

#[async_trait]
impl SavedRequests for Workspace {
    async fn run(&self, id: &str, chain: Vec<String>) -> Result<Arc<ItemReport>, String> {
        let sent = send_in_chain(&self.ctx, id, self.environment.as_deref(), chain).await;
        sent.map_err(|error| error.message)
    }
}

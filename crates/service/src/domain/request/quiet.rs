use std::{collections::HashMap, sync::Arc};

use s1post_runner::{Errand, ItemInfo, ItemReport, RunOptions};
use s1post_store::{Doc, new_id};

use super::{Compose, latest::Everywhere, plan::Plan, questions, recorder::Recorder};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        asks::Replies,
        console::{ConsoleBody, Level},
    },
};

/// Chạy một request đã lưu vì việc khác cần kết quả của nó: script vẫn chạy, biến vẫn được giữ lại, và
/// mọi thứ hiện ở console. Không vào lịch sử và không đổi khung response đang mở.
pub(crate) async fn send_quietly(
    ctx: &Ctx,
    request: &str,
    environment: Option<&str>,
) -> Result<Arc<ItemReport>, ApiError> {
    let environment = environment.map(str::to_owned);
    let everywhere = Everywhere::new(ctx, environment, HashMap::new(), Replies::default());
    everywhere.run(request, Errand::default()).await
}

impl Everywhere {
    pub(super) async fn run(
        &self,
        request: &str,
        errand: Errand,
    ) -> Result<Arc<ItemReport>, ApiError> {
        let ctx = &self.ctx;
        let id = request.to_owned();
        let doc = ctx
            .files(move |files| Ok(files.get(&id).ok().map(|entry| entry.doc.clone())))
            .await?
            .ok_or_else(|| ApiError::not_found("request này không còn trong workspace"))?;
        let Doc::Request(doc) = doc.as_ref() else {
            return Err(ApiError::invalid("chỉ gửi được một request"));
        };
        let name = doc.name.clone();
        let compose = Compose {
            doc: doc.as_ref().clone(),
            item: Some(request.to_owned()),
            environment: self.environment.clone(),
            answers: Some(self.answers.clone()),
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
        let options = RunOptions {
            errand,
            // Request gửi kèm tầng sau vẫn dùng kho cookie và cách giữ biến của lần này.
            saved_requests: Some(Arc::new(self.clone())),
            ..plan.options_among(ctx, &self.replies)
        };
        let runner = match &self.jar {
            Some(jar) => space.runner_with(&ctx.app, jar.clone())?,
            None => space.runner(&ctx.app)?,
        };
        let outcome = runner
            .run(&plan.collection, options, recorder.clone())
            .await?;
        if self.keeps_variables {
            plan.absorb(ctx, &outcome)?;
        }
        if self.jar.is_none() {
            space.save_cookies(&ctx.app)?;
        }
        recorder
            .answer()
            .ok_or_else(|| ApiError::internal("request chạy xong mà không có kết quả"))
    }
}
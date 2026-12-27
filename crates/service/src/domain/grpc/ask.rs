//! Hỏi server danh sách method (reflection), đi qua engine như một lời gọi.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use s1post_grpc_call::{build_head, read_address, reflect, sendable};
use s1post_runner::{
    ItemOutcome,
    call::{Answer, Call, CallError, Caller},
};

use super::Effective;
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        console::{ConsoleBody, Level},
        request::{plan::Plan, recorder::Recorder},
    },
    space::lock,
};

#[derive(Debug, Default)]
struct Asked(Mutex<Option<Vec<Vec<u8>>>>);

/// Chạy reflection như một lời gọi, để địa chỉ, metadata và xác thực được lo như khi gọi thật.
#[async_trait]
impl Caller for Asked {
    fn kind(&self) -> &'static str {
        "grpc"
    }

    async fn call(&self, call: Call) -> Result<Answer, CallError> {
        let address = read_address(&call.url).map_err(CallError::NotSent)?;
        call.gate
            .check(&address.url)
            .map_err(s1post_http::HttpError::Barred)?;
        let head = build_head(
            &sendable(&call.headers),
            call.auth.as_ref(),
            &address.url,
            None,
        )
        .map_err(CallError::NotSent)?;
        let mut options = call.options.clone();
        options.server_name = call.doc["options"]["serverName"]
            .as_str()
            .filter(|name| !name.is_empty())
            .map(str::to_owned);
        options.timeout = None;
        let files = reflect(&call.client, &options, &address.url, &head.headers)
            .await
            .map_err(|error| CallError::NotSent(error.to_string()))?;
        *lock(&self.0) = Some(files);
        // Không có gì để trả ngoài các file đã cất.
        Err(CallError::NotSent(String::new()))
    }
}

/// Lỗi trong là câu cho người dùng.
pub(super) async fn ask(
    ctx: &Ctx,
    plan: &Plan,
    effective: &Effective,
) -> Result<Result<Vec<Vec<u8>>, String>, ApiError> {
    let space = ctx.space()?;
    let asked = Arc::new(Asked::default());
    let runner = space.runner(&ctx.app)?;
    let mut options = plan.options(ctx);
    options.callers = vec![asked.clone()];
    let listener = Arc::new(Recorder::new(ctx.clone(), None, plan));
    let text = "App hỏi danh sách method của server này";
    let note = ConsoleBody::Log {
        level: Level::Info,
        values: vec![text.into()],
        masked: None,
    };
    let from = effective.from.as_deref().unwrap_or("grpc");
    ctx.app.console().write(ctx, from, None, note);
    runner
        .run(&plan.collection, options, listener.clone())
        .await?;
    if let Some(files) = lock(&asked.0).take() {
        return Ok(Ok(files));
    }
    let outcome = listener.answer().map(|item| item.outcome.clone());
    let reason = match outcome {
        Some(ItemOutcome::NotSent(reason)) => reason,
        Some(ItemOutcome::Failed(error)) => error.to_string(),
        _ => "không hỏi được server".to_owned(),
    };
    Ok(Err(listener.redactor().text(&reason).into_owned()))
}

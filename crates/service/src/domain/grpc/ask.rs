//! Asks the server for its methods (reflection), through the engine like a call.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use s1post_grpc_call::{build_head, read_address, reflect, sendable};
use s1post_runner::{
    ItemOutcome,
    call::{Answer, Call, CallError, Caller},
};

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

/// Runs reflection as a call, so address, metadata and auth are handled as for a real one.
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
        // Nothing to return besides the stored files.
        Err(CallError::NotSent(String::new()))
    }
}

/// The inner error is a sentence for the user.
pub(super) async fn ask(ctx: &Ctx, plan: &Plan) -> Result<Result<Vec<Vec<u8>>, String>, ApiError> {
    let space = ctx.space()?;
    let asked = Arc::new(Asked::default());
    let runner = space.runner(&ctx.app)?;
    let mut options = plan.options(ctx);
    options.callers = vec![asked.clone()];
    let listener = Arc::new(Recorder::new(ctx.clone(), None, plan));
    runner
        .run(&plan.collection, options, listener.clone())
        .await?;
    let item = listener.answer();
    let text = "The app asks this server for its list of methods";
    let note = ConsoleBody::Log {
        level: Level::Info,
        values: vec![text.into()],
        masked: None,
    };
    let about = item.as_ref().map(|item| &*item.item);
    ctx.app.console().write(ctx, "", about, note);
    if let Some(files) = lock(&asked.0).take() {
        return Ok(Ok(files));
    }
    let outcome = item.map(|item| item.outcome.clone());
    let reason = match outcome {
        Some(ItemOutcome::NotSent(reason)) => reason,
        Some(ItemOutcome::Failed(error)) => error.to_string(),
        _ => "could not ask the server".to_owned(),
    };
    Ok(Err(listener.redactor().text(&reason).into_owned()))
}

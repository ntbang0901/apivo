//! Sends a message on an open connection.

use std::sync::Arc;

use s1post_inspect::payload::{PayloadKind, encode};
use s1post_runner::FilledDoc;
use s1post_store::{Doc, SocketMessage};
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use super::{
    life::{bytes_of, max_mb, megabytes},
    session::{Session, not_connected},
};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::request::{
        Place, failure::BarredView, plan::Plan, recorder::Recorder, without_scripts,
    },
    live::{NewMessage, Side},
    space::lock,
};

#[derive(Deserialize, TS)]
pub(super) struct SendSocket {
    session: String,
    message: SocketMessage,
    place: Place,
}

#[derive(Debug, Default, Serialize, TS)]
pub(super) struct SentMessage {
    /// The message's row in the list. Empty when the message was held back.
    pub seq: Option<u64>,
    /// Variables that could not be replaced, sent as `{{name}}`.
    pub missing: Vec<String>,
    /// A vault item may not go to this host, so the message was not sent.
    pub barred: Option<BarredView>,
}

/// Variables are replaced with values at send time.
pub(super) async fn send(ctx: Ctx, params: SendSocket) -> Result<SentMessage, ApiError> {
    let session = ctx.space()?.sockets.open(&params.session)?;
    let _one_at_a_time = session.sending.lock().await;
    let link = session.link()?;
    let message = params.message;
    let filled = fill(&ctx, &session, &message.text, &params.place).await?;
    let missing = filled.missing;
    if let Err(barred) = filled.items.check(&link.url) {
        let barred = BarredView {
            name: barred.secret,
            host: barred.host,
            redirected: false,
        };
        return Ok(SentMessage {
            missing,
            barred: Some(barred),
            seq: None,
        });
    }
    let text = filled.doc["text"].as_str().unwrap_or_default().to_owned();
    let data = encode(message.kind, &text).map_err(ApiError::invalid)?;
    let max = max_mb(&lock(&session.state).view.doc);
    if max > 0 && data.len() > bytes_of(max) {
        return Err(ApiError::invalid(format!(
            "a {} MB message is over the {max} MB limit, so it was not sent. Raise the maximum message size in Settings",
            megabytes(data.len())
        )));
    }
    let binary = matches!(message.kind, PayloadKind::Base64 | PayloadKind::Hex);
    // Listed before writing to the network, so an answer never sits above its question.
    let row = NewMessage::new(Side::Sent, message.kind, data.clone());
    let seq = session.log.push(row);
    let sent = match binary {
        true => link.handle.binary(data.into()).await,
        false => link.handle.text(text).await,
    };
    if sent.is_err() {
        session.log.mark(seq, "could not be sent");
        return Err(not_connected());
    }
    Ok(SentMessage {
        seq: Some(seq),
        missing,
        barred: None,
    })
}

async fn fill(
    ctx: &Ctx,
    session: &Session,
    text: &str,
    place: &Place,
) -> Result<FilledDoc, ApiError> {
    let doc = lock(&session.state).view.doc.clone();
    let mut plan = Plan::of(ctx, Doc::WebSocket(Box::new(doc)), place).await?;
    without_scripts(&mut plan.collection);
    let recorder = Recorder::new(ctx.clone(), None, &plan).seeded(session.vaulted());
    let recorder = Arc::new(recorder);
    let runner = ctx.space()?.runner(&ctx.app)?;
    let options = plan.options(ctx);
    let filled = runner.fill(
        &plan.collection,
        options,
        json!({ "text": text }),
        recorder.clone(),
    );
    let filled = filled.await.map_err(ApiError::refused);
    session.protect(recorder.vaulted());
    filled
}

//! Một lời gọi từ nút Gọi tới khi stream đóng, cùng những lệnh gửi vào nó giữa chừng.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};

use s1post_grpc::Schema;
use s1post_grpc_call::{
    ClosedBy, GrpcCaller, Hint, NEEDS_TLS, NOT_TLS, Outcome, Schemas, descriptor_set,
};
use s1post_inspect::payload::PayloadKind;
use s1post_local::now;
use s1post_runner::{
    ItemOutcome, ItemReport, MASK, Redactor,
    call::{Answer, Live, Say, Signal, Viewer},
};
use s1post_store::new_id;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedSender;
use ts_rs::TS;

use super::{Effective, GrpcCompose, source};
use crate::{
    ApiError, App, ErrorCode,
    ctx::Ctx,
    domain::{
        console::{ConsoleBody, Level},
        request::{
            Failure,
            recorder::Recorder,
            report::{HopView, Pair, ResponseView, SendReport, SendState},
        },
        response::{StoredResponse, kind::ContentKind},
    },
    live::{Log, NewMessage, Side},
    space::lock,
};

/// Đầu gửi lệnh vào các lời gọi đang mở, theo workspace và tên lần gửi.
static OPEN: LazyLock<Mutex<Senders>> = LazyLock::new(Mutex::default);

type Senders = HashMap<(String, String), UnboundedSender<Say>>;

#[derive(Deserialize, TS)]
#[ts(rename = "GrpcCallParams")]
pub(super) struct Params {
    /// Tên do giao diện đặt, để gửi thêm tin và hủy.
    send: String,
    /// Tên kho tin của tab này. Mỗi lời gọi bắt đầu với một kho trống.
    log: String,
    request: GrpcCompose,
}

#[derive(Deserialize, TS)]
#[ts(rename = "GrpcSayParams")]
pub(super) struct SayParams {
    send: String,
    text: String,
}

#[derive(Deserialize, TS)]
#[ts(rename = "GrpcFinishParams")]
pub(super) struct FinishParams {
    send: String,
}

fn tell(ctx: &Ctx, send: String, say: Say) -> Result<(), ApiError> {
    let key = (ctx.space()?.id.clone(), send);
    let sent = lock(&OPEN).get(&key).map(|open| open.send(say).is_ok());
    match sent {
        Some(true) => Ok(()),
        _ => Err(ApiError::refused("lời gọi này đã đóng")),
    }
}

pub(super) async fn say(ctx: Ctx, params: SayParams) -> Result<(), ApiError> {
    tell(&ctx, params.send, Say::Message(params.text))
}

pub(super) async fn finish(ctx: Ctx, params: FinishParams) -> Result<(), ApiError> {
    tell(&ctx, params.send, Say::Finish)
}

fn not_sent(at: i64, error: Failure) -> SendReport {
    SendReport {
        id: new_id(),
        at,
        state: SendState::NotSent,
        error: Some(error),
        ..SendReport::default()
    }
}

/// Định nghĩa đưa cho engine: từ file thì đã biên dịch sẵn, không thì bản đã hỏi server.
struct Definitions {
    app: App,
    workspace: String,
    files: Option<Arc<Schema>>,
}

impl Schemas for Definitions {
    fn find(&self, origin: &str) -> Result<Option<Arc<Schema>>, String> {
        if let Some(schema) = &self.files {
            return Ok(Some(schema.clone()));
        }
        let kept = self.app.db().grpc_schema(&self.workspace, origin);
        let kept = kept.map_err(|error| error.to_string())?;
        // Bản đã giữ mà hỏng thì hỏi lại.
        Ok(kept
            .and_then(|kept| Schema::from_set(&kept.descriptor).ok())
            .map(Arc::new))
    }

    fn keep(&self, origin: &str, files: &[Vec<u8>]) {
        let set = descriptor_set(files);
        // Không giữ được thì lần sau hỏi lại, lời gọi này vẫn đi.
        let _ = self
            .app
            .db()
            .keep_grpc_schema(&self.workspace, origin, &set);
    }
}

pub(super) async fn call(ctx: Ctx, params: Params) -> Result<SendReport, ApiError> {
    let space = ctx.space()?.clone();
    let compose = params.request;
    let effective = compose.definition(&ctx).await?;
    let plan = compose.plan(&ctx).await?;
    let at = now();
    let files = match compiled(&ctx, &effective).await? {
        Ok(files) => files,
        Err(reason) => return Ok(not_sent(at, Failure::not_sent(&reason))),
    };
    let runner = match space.runner(&ctx.app) {
        Ok(runner) => runner,
        Err(error) if error.code == ErrorCode::Refused => {
            return Ok(not_sent(at, Failure::certificate_file(error.message)));
        }
        Err(error) => return Err(error),
    };
    let recorder = Arc::new(Recorder::new(ctx.clone(), Some(params.send.clone()), &plan));
    space.logs.forget(&params.log);
    let log = space.logs.open(&ctx, &params.log)?;
    let watch = Watch {
        log,
        recorder: recorder.clone(),
    };
    let stop = space.begin(&params.send);
    let (viewer, say) = Viewer::new(Arc::new(watch), stop);
    let key = (space.id.clone(), params.send.clone());
    lock(&OPEN).insert(key.clone(), say);
    let definitions = Definitions {
        app: ctx.app.clone(),
        workspace: space.id.clone(),
        files,
    };
    let mut options = plan.options(&ctx);
    options.callers = vec![Arc::new(GrpcCaller::new(Arc::new(definitions)))];
    options.viewer = Some(viewer);
    let outcome = runner
        .run(&plan.collection, options, recorder.clone())
        .await;
    lock(&OPEN).remove(&key);
    space.finish(&params.send);
    plan.absorb(&ctx, &outcome?)?;

    let mut report = recorder.finish(at);
    let Some(item) = recorder.answer() else {
        return Ok(report);
    };
    match &item.outcome {
        ItemOutcome::Called(answer) => {
            let vaulted = recorder.vaulted();
            report.hops = vec![HopView::called(answer, &recorder.redactor()).without(&vaulted)];
            answered(&ctx, &mut report, answer, &vaulted);
            note(
                &ctx,
                &params.send,
                &item,
                &compose,
                &report,
                &recorder.redactor(),
                &match ctx.app.vault().is_shown_in_console() {
                    true => Redactor::off(),
                    false => recorder.vaulted(),
                },
            );
        }
        _ => report.grpc = hinted(&report),
    }
    Ok(report)
}

/// Lỗi trong là câu cho người dùng.
async fn compiled(
    ctx: &Ctx,
    effective: &Effective,
) -> Result<Result<Option<Arc<Schema>>, String>, ApiError> {
    if !effective.uses_files() {
        return Ok(Ok(None));
    }
    let loaded = source::load(ctx, &effective.definition, false).await?;
    Ok(match &loaded.schema {
        Some(schema) => Ok(Some(schema.clone())),
        None => Err(loaded.why_not()),
    })
}

/// Đưa kết quả vào báo cáo và cất body để khung response đọc như của request HTTP.
fn answered(ctx: &Ctx, report: &mut SendReport, answer: &Answer, vaulted: &Redactor) {
    let view = vaulted.known_value(answer.view.clone());
    let view: Outcome = serde_json::from_value(view).unwrap_or_default();
    let text = String::from_utf8_lossy(&answer.body);
    let body: bytes::Bytes = vaulted.known(&text).into_owned().into();
    let pairs = |list: &[(String, String)]| {
        list.iter()
            .map(|(name, value)| Pair {
                name: name.clone(),
                value: value.clone(),
                secret: false,
            })
            .collect()
    };
    report.response = Some(ResponseView {
        status: 200,
        reason: "OK".into(),
        version: "HTTP/2".into(),
        headers: pairs(&view.metadata),
        trailers: pairs(&view.trailers),
        mime: "application/json".into(),
        language: ContentKind::Json,
        size: body.len() as u64,
        ..ResponseView::default()
    });
    report.grpc = Some(view);
    ctx.app.responses().put(
        &report.id,
        StoredResponse {
            mime: "application/json".into(),
            kind: ContentKind::Json,
            body,
        },
    );
}

/// Một dòng console cho lời gọi, đã che như mọi thứ ở console.
fn note(
    ctx: &Ctx,
    send: &str,
    item: &ItemReport,
    compose: &GrpcCompose,
    report: &SendReport,
    redactor: &Redactor,
    vaulted: &Redactor,
) {
    let (Some(view), ItemOutcome::Called(answer)) = (&report.grpc, &item.outcome) else {
        return;
    };
    let pairs = |list: &[(String, String)]| {
        let entries = list.iter();
        let entries = entries.map(|(name, value)| (name.clone(), Value::from(value.clone())));
        Value::Object(entries.collect())
    };
    let sent: Vec<(String, String)> = answer
        .sent
        .iter()
        .map(|header| (header.name.clone(), header.value.clone()))
        .collect();
    let title = format!(
        "gRPC {} {} → {} {}",
        compose.doc.method, answer.url, view.code, view.name
    );
    let detail = json!({
        "sent": view.sent,
        "received": view.received,
        "requestMetadata": pairs(&sent),
        "responseMetadata": pairs(&view.metadata),
        "trailers": pairs(&view.trailers),
    });
    let values = [Value::from(title), detail];
    let masked: Vec<Value> = values
        .iter()
        .cloned()
        .map(|value| redactor.value(value))
        .collect();
    let values: Vec<Value> = values
        .into_iter()
        .map(|value| vaulted.known_value(value))
        .collect();
    let body = ConsoleBody::Log {
        level: Level::Info,
        masked: (masked != values).then_some(masked),
        values,
    };
    ctx.app.console().write(ctx, send, Some(&item.item), body);
}

/// Lỗi mà app đoán được cách sửa.
fn hinted(report: &SendReport) -> Option<Outcome> {
    let message = &report.error.as_ref()?.message;
    let hint = if message == NOT_TLS {
        Hint::UsePlain
    } else if message == NEEDS_TLS {
        Hint::UseTls
    } else {
        let (_, names) = message.split_once("sai tên miền: chứng chỉ cấp cho ")?;
        let name = names.split([',', ' ']).next()?;
        Hint::ServerName(name.to_owned())
    };
    Some(Outcome {
        hint: Some(hint),
        closed_by: ClosedBy::Network,
        ..Outcome::default()
    })
}

/// Đưa chuyện của lời gọi vào kho tin.
struct Watch {
    log: Log,
    recorder: Arc<Recorder>,
}

impl Watch {
    fn status(&self, text: String, tags: Vec<(String, String)>) {
        let mut line = NewMessage::new(Side::Other, PayloadKind::Text, text);
        line.tags = tags;
        self.log.push(line);
    }
}

fn tags<'a>(headers: impl Iterator<Item = &'a s1post_core::Header>) -> Vec<(String, String)> {
    headers
        .map(|header| {
            let secret = header.name.eq_ignore_ascii_case("authorization");
            let value = if secret {
                MASK.to_owned()
            } else {
                header.value.clone()
            };
            (header.name.clone(), value)
        })
        .collect()
}

impl Live for Watch {
    fn on(&self, signal: Signal<'_>) {
        match signal {
            Signal::Opened {
                sent, connection, ..
            } => {
                self.log.protect(self.recorder.vaulted());
                let tls = connection.tls.as_ref().map_or_else(
                    || "không TLS".to_owned(),
                    |tls| tls.version.replace("TLSv", "TLS "),
                );
                self.status(format!("Đã nối, HTTP/2, {tls}"), tags(sent.iter()));
            }
            Signal::Answered { headers } => {
                self.status("Server gửi metadata".into(), tags(headers.iter()));
            }
            Signal::Message { outgoing, text, .. } => {
                let side = if outgoing {
                    // Tin vừa thay biến có thể mang giá trị mới lấy từ két.
                    self.log.protect(self.recorder.vaulted());
                    Side::Sent
                } else {
                    Side::Received
                };
                let data = text.to_owned();
                self.log
                    .push(NewMessage::new(side, PayloadKind::Json, data));
            }
            Signal::Notice(text) => self.status(text.to_owned(), vec![]),
        }
    }
}

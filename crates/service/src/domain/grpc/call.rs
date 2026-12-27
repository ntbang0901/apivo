//! Một lời gọi từ nút Gọi tới khi stream đóng, cùng những lệnh gửi vào nó giữa chừng.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};

use s1post_grpc::Schema;
use s1post_grpc_call::{GrpcCaller, Hint, Schemas, descriptor_set};
use s1post_local::now;
use s1post_runner::{
    ItemOutcome, Redactor,
    call::{Say, Viewer},
};
use s1post_store::new_id;
use serde::Deserialize;
use tokio::sync::mpsc::UnboundedSender;
use ts_rs::TS;

use super::{
    Effective, GrpcCompose,
    report::{answered, hinted, note, suggesting},
    source,
    watch::Watch,
};
use crate::{
    ApiError, App, ErrorCode,
    ctx::Ctx,
    domain::{
        asks::Replies,
        request::{
            Failure,
            recorder::Recorder,
            report::{HopView, SendReport, SendState},
        },
    },
    space::lock,
};

/// Đầu gửi lệnh vào các lời gọi đang mở, theo workspace và tên lần gửi.
static OPEN: LazyLock<Mutex<Senders>> = LazyLock::new(Mutex::default);

/// `PERMISSION_DENIED` và `UNAUTHENTICATED`, như 403 và 401 của HTTP.
const REFUSED: [u32; 2] = [7, 16];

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
        Err(reason) => {
            return Ok(SendReport {
                grpc: Some(suggesting(Hint::Definition)),
                ..not_sent(at, Failure::not_sent(&reason))
            });
        }
    };
    let runner = match space.runner(&ctx.app) {
        Ok(runner) => runner,
        Err(error) if error.code == ErrorCode::Refused => {
            return Ok(not_sent(at, Failure::certificate_file(error.message)));
        }
        Err(error) => return Err(error),
    };
    let recorder = Arc::new(Recorder::new(ctx.clone(), Some(params.send.clone()), &plan));
    space.logs.remove(&params.log);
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
    let replies = Replies::of_send(&params.send);
    replies.overheard.join(recorder.clone());
    let mut options = plan.options_among(&ctx, &replies);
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
            let code = report.grpc.as_ref().map(|outcome| outcome.code);
            if code.is_some_and(|code| REFUSED.contains(&code)) {
                report.stale = replies.vault.outside.drop_stale(&ctx.app);
            }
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

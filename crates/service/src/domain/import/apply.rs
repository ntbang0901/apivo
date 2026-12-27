//! Ghi lần nhập vào workspace theo lựa chọn của người dùng, và hoàn tác.

use std::sync::Arc;

use s1post_shared::import::{
    plan::Plan,
    writer::{FileChoice, ImportDone, Writer, needs_key},
};
use serde::Deserialize;
use ts_rs::TS;

use super::{ImportId, journal};
use crate::{ApiError, ctx::Ctx};

#[derive(Deserialize, TS)]
pub(super) struct ApplyImport {
    id: String,
    choices: Vec<FileChoice>,
}

pub(super) async fn apply(ctx: Ctx, params: ApplyImport) -> Result<ImportDone, ApiError> {
    let space = ctx.space()?.id.clone();
    let imports = ctx.app.imports();
    let plan = imports.take(&params.id, &space)?;
    match write(&ctx, plan.clone(), params.choices).await {
        Ok((done, steps)) => {
            imports.remember(params.id, steps);
            Ok(done)
        }
        Err(error) => {
            // Chưa ghi được gì thì người dùng còn sửa lựa chọn rồi bấm lại.
            imports.keep(params.id, plan);
            Err(error)
        }
    }
}

async fn write(
    ctx: &Ctx,
    plan: Arc<Plan>,
    choices: Vec<FileChoice>,
) -> Result<(ImportDone, journal::Done), ApiError> {
    // Hỏi khóa mã hóa trước khi giữ workspace, vì hệ điều hành có thể hiện hộp thoại chờ người dùng.
    if needs_key(&plan, &choices) {
        ctx.app.key()?;
    }
    journal::run(ctx, move |desk| {
        let mut writer = Writer::new(desk);
        writer.write(&plan, &choices)?;
        Ok(writer.done)
    })
    .await
}

pub(super) async fn undo(ctx: Ctx, params: ImportId) -> Result<(), ApiError> {
    let imports = ctx.app.imports();
    let done = imports.take_done(&params.id, &ctx.space()?.id)?;
    journal::undo(&ctx, done).await.map_err(|(error, rest)| {
        if let Some(rest) = rest {
            imports.remember(params.id, rest);
        }
        error
    })
}

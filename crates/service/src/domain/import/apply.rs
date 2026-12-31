//! Writes an import into the workspace according to the user's choices, and undoes it.

use std::sync::Arc;

use apivo_shared::import::{
    plan::Plan,
    writer::{FileChoice, ImportDone, Writer, needs_key},
};
use serde::Deserialize;
use ts_rs::TS;

use super::{ImportId, journal};
use crate::{ApiError, ctx::Ctx, domain::spec};

#[derive(Deserialize, TS)]
pub(super) struct ApplyImport {
    id: String,
    choices: Vec<FileChoice>,
}

pub(super) async fn apply(ctx: Ctx, params: ApplyImport) -> Result<ImportDone, ApiError> {
    let space = ctx.space()?.id.clone();
    let imports = ctx.app.imports();
    let plan = imports.take(&params.id, &space)?;
    let files: Vec<String> = params.choices.iter().map(|one| one.file.clone()).collect();
    match write(&ctx, plan.clone(), params.choices).await {
        Ok((done, steps)) => {
            imports.remember(params.id, steps);
            spec::trust_imported(&ctx, plan.spec_sources(files.iter().map(String::as_str)))?;
            Ok(done)
        }
        Err(error) => {
            // With nothing written yet the user can change choices and press again.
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
    // Ask for the encryption key before holding the workspace, since the OS may show a prompt.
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

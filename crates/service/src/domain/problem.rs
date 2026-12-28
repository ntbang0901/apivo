//! The Problems section: checks the whole workspace directory and applies fixes the app can make.

use s1post_store::{Finding, Fix, StoreError, apply_fix, lint};
use serde::Deserialize;
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    route::{Nothing, Route},
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("problem.list", list),
        Route::new("problem.fix", fix),
    ]
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<Finding>, ApiError> {
    ctx.blocking(|ctx| {
        let vault = ctx.db().vault_items()?;
        let names: Vec<String> = vault.into_iter().map(|item| item.name).collect();
        Ok(lint(&ctx.space()?.root, Some(&names)))
    })
    .await
}

#[derive(Deserialize, TS)]
struct FixProblem {
    path: String,
    fix: Fix,
}

async fn fix(ctx: Ctx, params: FixProblem) -> Result<(), ApiError> {
    let root = ctx.space()?.root.clone();
    ctx.files(move |files| {
        // Only applies a fix the check right now also proposes, so a foreign path cannot be
        // written.
        let still_there = lint(&root, None)
            .iter()
            .any(|found| found.path == params.path && found.fix.as_ref() == Some(&params.fix));
        if !still_there {
            return Err(StoreError::Refused(
                "this problem no longer exists; check the list again".into(),
            ));
        }
        apply_fix(&root, &params.path, &params.fix)?;
        files.reload()?;
        files.reload_manifest()?;
        Ok(())
    })
    .await
}

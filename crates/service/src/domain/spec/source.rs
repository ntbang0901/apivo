//! Whether this machine may read a specification, and reading it with the app's settings.

use apivo_shared::{
    import::environment_variables,
    spec::{self, Source},
};
use apivo_store::Tree;
use serde_json::{Map, Value};

use crate::{ApiError, ctx::Ctx, domain::import};

/// Addresses and outside files this machine's user chose. Another person's collection file cannot
/// make the app read or call anything.
const TRUSTED: &str = "specs.trusted";

fn chosen(ctx: &Ctx) -> Result<Vec<String>, ApiError> {
    let saved = ctx.db().state("", TRUSTED)?;
    Ok(saved
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default())
}

/// Where the source written in a collection, or given by an agent, points.
pub(crate) fn find(ctx: &Ctx, text: &str) -> Result<Source, ApiError> {
    if spec::is_share(text)
        && !ctx.app.settings().files.allow_outside
        && !chosen(ctx)?.iter().any(|one| one == text.trim())
    {
        return Err(outside());
    }
    Ok(spec::locate(&ctx.space()?.root, text)?)
}

pub(crate) fn outside() -> ApiError {
    ApiError::refused(
        "the specification is outside the workspace; choose the file again to let the app read it",
    )
}

pub(crate) fn trust(ctx: &Ctx, source: &Source) -> Result<(), ApiError> {
    let mut known = chosen(ctx)?;
    let name = source.key();
    if !known.contains(&name) {
        known.push(name);
        ctx.db()
            .set_state("", TRUSTED, Some(&serde_json::to_value(known)?))?;
    }
    Ok(())
}

pub(crate) fn may_read(ctx: &Ctx, source: &Source) -> Result<bool, ApiError> {
    Ok(match source {
        Source::File(_, true) => true,
        Source::File(..) if ctx.app.settings().files.allow_outside => true,
        _ => chosen(ctx)?.contains(&source.key()),
    })
}

pub(crate) async fn fresh(
    ctx: &Ctx,
    source: &Source,
    options: Map<String, Value>,
) -> Result<Tree, ApiError> {
    let names = ctx.files(|files| Ok(environment_variables(files))).await?;
    let connect = || import::downloader(ctx);
    Ok(spec::fresh(&connect, names, source, options).await?)
}

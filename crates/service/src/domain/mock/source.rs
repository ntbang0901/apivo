//! Reads code mock sources: which files may be read, and what must be read outside the workspace
//! lock.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use apivo_mock::{DATASET_GONE, Fetched, dataset_of, dataset_tables, is_link};
use apivo_runner::Datasets;
use apivo_store::{MockFrom, MockSourceKind};

use super::{code::download, make::refused};
use crate::{ApiError, ctx::Ctx, domain::dataset::datasets_through};

/// Separate from the dataset list: letting a mock read a file does not let scripts read it.
const CHOSEN: &str = "mocks.trusted";

fn chosen(ctx: &Ctx) -> Result<Vec<PathBuf>, ApiError> {
    let saved = ctx.db().state("", CHOSEN)?;
    Ok(saved
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default())
}

/// A file outside the workspace is read when this machine's user chose it to build the mock, or
/// allowed any file in Settings. A path written by someone else's mock is not readable.
pub(super) fn may_read(ctx: &Ctx) -> Result<impl Fn(&Path) -> bool + Send + use<>, ApiError> {
    let everything = ctx.app.settings().files.allow_outside;
    let chosen = chosen(ctx)?;
    Ok(move |file: &Path| everything || chosen.iter().any(|one| one == file))
}

/// Remembers files the user chose, so later regeneration can read them.
pub(super) fn remember(ctx: &Ctx, files: &[PathBuf]) -> Result<(), ApiError> {
    let mut known = chosen(ctx)?;
    let before = known.len();
    for file in files {
        if let Ok(real) = file.canonicalize()
            && !known.contains(&real)
        {
            known.push(real);
        }
    }
    if known.len() != before {
        ctx.db()
            .set_state("", CHOSEN, Some(&serde_json::to_value(known)?))?;
    }
    Ok(())
}

/// The part of the source read first: a document at a link, or a dataset's tables.
pub(super) async fn fetch(ctx: &Ctx, from: &MockFrom) -> Result<Fetched, ApiError> {
    match from.kind {
        MockSourceKind::Spec if is_link(&from.source) => {
            download(ctx, &from.source).await.map(Fetched::Document)
        }
        MockSourceKind::Dataset => {
            let may_read = may_read(ctx)?;
            let wanted = from.source.clone();
            let pick = ctx
                .files(move |files| {
                    let found = dataset_of(files, &wanted, &may_read).map_err(refused)?;
                    found.ok_or_else(|| refused(DATASET_GONE.to_owned()))
                })
                .await?;
            let (cache, trusted) = (ctx.dataset_cache(), ctx.trusted_files()?);
            tokio::task::spawn_blocking(move || {
                let outside = |file: &Path| trusted.allows(file);
                let tables = dataset_tables(&pick, &cache, &outside).map_err(ApiError::refused)?;
                Ok(Fetched::Tables {
                    name: pick.name,
                    tables,
                })
            })
            .await?
        }
        _ => Ok(Fetched::Nothing),
    }
}

/// `pm.datasets` for mock code. The mock lives in the app, so it holds it weakly.
pub(super) fn datasets(ctx: &Ctx) -> Option<Arc<dyn Datasets>> {
    let workspace = ctx.space.as_ref()?.id.clone();
    let app = ctx.app.downgrade();
    let monitor = ctx.monitor.clone();
    Some(datasets_through(ctx.app.datasets().results(), move || {
        let app = app.upgrade()?;
        let space = app.space(&workspace);
        Some(Ctx {
            app,
            space,
            monitor: monitor.clone(),
            agent: None,
        })
    }))
}

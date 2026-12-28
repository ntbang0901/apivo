//! Warns when passwords, tokens or keys sit in plain text in workspace files, and moves them away.
//!
//! Found values never leave Rust: the UI gets only the location and a masked copy, and points back
//! to that location to act on the value.

mod check;
mod chosen;
mod code;
mod fix;
mod history;
mod ignore;
mod mark;
mod moving;
mod page;
mod patterns;
mod replace;
mod run;
mod settings;
mod sources;
mod spots;
mod undo;

use s1post_shared::scan::ScanMode;
use s1post_store::Doc;
use serde::Deserialize;
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Route};

pub(crate) use check::{judge, refuse_new_secrets, refuse_new_secrets_in_preset};
pub(crate) use undo::ScanState;

/// The workspace blocks plain-text secrets until they are handled.
pub(crate) fn blocks(ctx: &Ctx) -> Result<bool, ApiError> {
    Ok(ctx.scan_settings()?.mode == ScanMode::Block)
}

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("scan.settings", settings::read),
        Route::new("scan.setMode", settings::set_mode),
        Route::new("scan.check", check::check),
        Route::new("scan.commit", check::commit),
        Route::new("scan.ignore", ignore::ignore),
        Route::new("scan.move", fix::keep),
        Route::new("scan.undo", undo::undo),
        Route::new("scan.run", run::run),
        Route::new("scan.stop", run::stop),
        Route::new("scan.history", history::history),
        Route::new("scan.list", page::list),
        Route::new("scan.places", page::places),
        Route::new("scan.mark", mark::mark),
        Route::new("scan.kinds", patterns::kinds),
        Route::new("scan.patterns", patterns::list),
        Route::new("scan.savePattern", patterns::add),
        Route::new("scan.removePattern", patterns::remove),
        Route::new("scan.tryPattern", patterns::check),
    ]
}

/// One item to examine.
#[derive(Clone, Deserialize, TS)]
#[ts(optional_fields)]
struct ScanItem {
    id: String,
    /// The version being edited, used instead of the file's.
    doc: Option<Doc>,
    /// Where it will be saved, when the item has no file yet.
    parent: Option<String>,
}

/// The content of each item mentioned. An item without an edited version is read from the file;
/// without a file it is skipped.
async fn docs(ctx: &Ctx, items: Vec<ScanItem>) -> Result<Vec<(String, Doc)>, ApiError> {
    ctx.files(move |files| {
        let docs = items.into_iter().filter_map(|item| {
            let saved = || {
                files
                    .get(&item.id)
                    .ok()
                    .filter(|entry| entry.problem.is_none())
                    .map(|entry| entry.doc.as_ref().clone())
            };
            let doc = item.doc.or_else(saved)?;
            Some((item.id, doc))
        });
        Ok(docs.collect())
    })
    .await
}

//! Replacing for an agent, which writes the result itself so it can ask and journal first.

use apivo_inspect::find::Finder;
use apivo_store::Doc;
use serde_json::Value;

use super::{
    SearchScope,
    change::{Shown, changed},
    problems::problems,
    source,
};
use crate::{ApiError, ctx::Ctx};

/// One item before and after replacing. Nothing is written yet.
pub(crate) struct Rewritten {
    pub id: String,
    pub before: Doc,
    pub after: Doc,
    pub revision: String,
    pub hits: usize,
    /// What would break, by name.
    pub problems: Vec<Value>,
}

/// `scope` as in `search.find`. Fields that `shown` hides part of neither match nor change, so the
/// answer says nothing about what is hidden there.
pub(crate) async fn rewritten(
    ctx: &Ctx,
    scope: Value,
    with: String,
    shown: impl Fn(&Doc) -> Result<Value, ApiError> + Send + 'static,
) -> Result<Vec<Rewritten>, ApiError> {
    let scope: SearchScope = serde_json::from_value(scope)?;
    let finder = Finder::new(&scope.query.clone().into())?;
    let sources = ctx.files(move |files| {
        files.reload()?;
        let sources = source::sources(files, &scope)?;
        Ok((sources.list, scope.filter.places))
    });
    let (sources, places) = sources.await?;
    ctx.blocking(move |_| {
        let shown: Shown<'_> = &shown;
        let mut found = vec![];
        for source in &sources {
            let change = changed(source, &finder, &with, &places, None, Some(shown))?;
            let Some(change) = change else { continue };
            // Without a revision there is no file yet.
            let Some(revision) = change.revision.clone() else {
                continue;
            };
            let problems = problems(&change).into_iter().map(serde_json::to_value);
            found.push(Rewritten {
                problems: problems.collect::<Result<_, _>>()?,
                id: change.id,
                before: change.before,
                after: change.after,
                revision,
                hits: change.hits,
            });
        }
        Ok(found)
    })
    .await
}

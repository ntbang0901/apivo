//! Keeps mock code matching the source it was generated from.

use s1post_mock::{Freshness, apply_made, freshness, from_source, write_made};
use s1post_store::{Doc, MockAnswers, MockFrom, MockSourceKind};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{code::mock_doc, make::refused, source};
use crate::{ApiError, ctx::Ctx};

/// Mock code compared with its source.
#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
pub(super) enum SyncState {
    /// Nothing to do.
    Current,
    /// The source changed and code was regenerated.
    Updated,
    /// The source changed but the code was edited by hand; the user chooses.
    Edited,
    Failed {
        message: String,
    },
}

#[derive(Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum SyncChoice {
    /// Keeps the code and stops asking until the source changes again.
    Keep,
    /// Writes the two files as merged by the user.
    Take { main: String, rest: String },
}

/// The source of mock code.
async fn source_of(ctx: &Ctx, mock: &str) -> Result<Option<MockFrom>, ApiError> {
    let id = mock.to_owned();
    ctx.files(move |files| {
        let (doc, _) = mock_doc(files, &id)?;
        Ok(doc.from.filter(|_| doc.answers == MockAnswers::Code))
    })
    .await
}

async fn settle(ctx: &Ctx, mock: &str, choice: Option<SyncChoice>) -> Result<SyncState, ApiError> {
    let Some(from) = source_of(ctx, mock).await? else {
        return Ok(SyncState::Current);
    };
    // With auto-update off the source is not reread, so links are not downloaded every run.
    if choice.is_none() && !from.sync {
        return Ok(SyncState::Current);
    }
    let fetched = source::fetch(ctx, &from).await?;
    let may_read = source::may_read(ctx)?;
    let id = mock.to_owned();
    // Writing the file under someone typing would make their save a conflict.
    let is_typing = ctx.db().drafts(&ctx.space()?.id)?.contains_key(mock);
    ctx.files(move |files| {
        let made = from_source(files, &from, &fetched, &may_read).map_err(refused)?;
        let (mut doc, revision) = mock_doc(files, &id)?;
        let state = match choice {
            Some(SyncChoice::Keep) => {
                if let Some(from) = &mut doc.from {
                    from.hash = made.hash();
                }
                SyncState::Current
            }
            Some(SyncChoice::Take { main, rest }) => {
                write_made(&mut doc, &main, Some(&rest));
                if let Some(from) = &mut doc.from {
                    from.hash = made.hash();
                }
                SyncState::Updated
            }
            None => match freshness(&doc, &made) {
                Freshness::Edited => return Ok(SyncState::Edited),
                Freshness::Untouched if is_typing => return Ok(SyncState::Edited),
                Freshness::Untouched => {
                    apply_made(&mut doc, &made);
                    SyncState::Updated
                }
                Freshness::Current if from.hash == made.hash() => return Ok(SyncState::Current),
                // The code already matches; only record the stamp.
                Freshness::Current => {
                    apply_made(&mut doc, &made);
                    SyncState::Current
                }
            },
        };
        files.save(&id, Doc::Mock(Box::new(doc)), Some(&revision))?;
        Ok(state)
    })
    .await
}

/// Regenerates when the source changed and nobody edited. Source errors are returned for the user.
pub(super) async fn sync(ctx: &Ctx, mock: &str, choice: Option<SyncChoice>) -> SyncState {
    settle(ctx, mock, choice)
        .await
        .unwrap_or_else(|error| SyncState::Failed {
            message: error.message,
        })
}

/// Collection and dataset sources follow while the mock runs; files and links are checked only when
/// running or opening the mock.
pub(super) async fn follows_workspace(ctx: &Ctx, mock: &str) -> bool {
    let id = mock.to_owned();
    let found = ctx.files(move |files| {
        let (doc, _) = mock_doc(files, &id)?;
        let follows = doc.from.is_some_and(|from| {
            let here = [MockSourceKind::Collection, MockSourceKind::Dataset];
            from.sync && here.contains(&from.kind)
        });
        Ok(follows && doc.answers == MockAnswers::Code)
    });
    found.await.unwrap_or(false)
}

/// A generated file that differs from the current one.
#[derive(Serialize, TS)]
pub(super) struct SyncFile {
    /// Path relative to the mock directory.
    name: String,
    current: String,
    generated: String,
}

pub(super) async fn preview(ctx: &Ctx, mock: &str) -> Result<Vec<SyncFile>, ApiError> {
    let Some(from) = source_of(ctx, mock).await? else {
        return Ok(vec![]);
    };
    let fetched = source::fetch(ctx, &from).await?;
    let may_read = source::may_read(ctx)?;
    let id = mock.to_owned();
    ctx.files(move |files| {
        let made = from_source(files, &from, &fetched, &may_read).map_err(refused)?;
        let (doc, _) = mock_doc(files, &id)?;
        let scenario = doc.default_scenario();
        let main = scenario
            .and_then(|one| one.code.clone())
            .unwrap_or_default();
        let name = scenario.map_or_else(|| "default".to_owned(), |one| one.name.clone());
        let rest = doc
            .helpers
            .iter()
            .flatten()
            .find(|one| one.name == "rest")
            .map(|one| one.code.clone())
            .unwrap_or_default();
        Ok(vec![
            SyncFile {
                name: format!("{name}.js"),
                current: main,
                generated: made.main,
            },
            SyncFile {
                name: "lib/rest.js".into(),
                current: rest,
                generated: made.rest,
            },
        ])
    })
    .await
}

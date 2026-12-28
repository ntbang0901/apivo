//! Code mocks: build from a source, import from Postman, and convert from example mocks.

use std::path::{Path, PathBuf};

use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_exchange::postman_mocks;
use s1post_mock::{
    BLANK, Fetched, add_code_mock, add_postman, apply_made, from_source, from_spec, is_link,
    new_code_mock, source_path, stored_path, write_made,
};
use s1post_store::{
    Doc, MockAnswers, MockDoc, MockFrom, MockMode, MockSourceKind, Place, StoreError, Workspace,
};
use serde_json::Value;

use super::{make::refused, source};
use crate::{ApiError, ctx::Ctx, domain::import};

/// How the user wants to build the code mock.
#[derive(Clone, Copy, Default)]
pub(super) struct Wanted {
    pub mode: MockMode,
    pub sync: bool,
}

/// Where a spec's text comes from: a local file, a link, or the content itself.
enum Spec {
    File(String),
    Link(String),
    Content(Vec<u8>),
}

fn spec(root: &Path, source: &Value) -> Result<Spec, ApiError> {
    let text = |key: &str| source[key].as_str().unwrap_or_default();
    Ok(match text("type") {
        "path" => Spec::File(text("path").to_owned()),
        "file" => Spec::Content(
            STANDARD
                .decode(text("content"))
                .map_err(|_| ApiError::invalid("the content of the uploaded file is corrupted"))?,
        ),
        _ => {
            let typed = text("text").trim();
            let line = typed.trim_matches(['"', '\'']);
            if is_link(line) && !line.contains(char::is_whitespace) {
                Spec::Link(line.to_owned())
            } else if !line.contains('\n') && source_path(root, line).is_file() {
                Spec::File(line.to_owned())
            } else {
                Spec::Content(text("text").as_bytes().to_vec())
            }
        }
    })
}

pub(super) async fn download(ctx: &Ctx, link: &str) -> Result<Vec<u8>, ApiError> {
    let downloader = import::downloader(ctx)?.map_err(ApiError::refused)?;
    let (bytes, _) = downloader.get(link).await.map_err(ApiError::refused)?;
    Ok(bytes)
}

fn from(kind: MockSourceKind, source: String, wanted: Wanted) -> MockFrom {
    MockFrom {
        kind,
        source,
        mode: wanted.mode,
        sync: wanted.sync,
        ..MockFrom::default()
    }
}

/// Builds a code mock from a collection, data table, dataset or the sample cart.
pub(super) async fn make_from(
    ctx: &Ctx,
    kind: MockSourceKind,
    text: String,
    wanted: Wanted,
    environment: Option<String>,
) -> Result<String, ApiError> {
    let text = if kind == MockSourceKind::Rows {
        let root = ctx.space()?.root.clone();
        let paths: Vec<PathBuf> = text.lines().map(|line| source_path(&root, line)).collect();
        // The user just picked these files.
        source::remember(ctx, &paths)?;
        let stored = paths.iter().map(|path| stored_path(&root, path));
        stored.collect::<Vec<_>>().join("\n")
    } else {
        text
    };
    // The sample cart has no source to follow.
    let wanted = Wanted {
        sync: wanted.sync && kind != MockSourceKind::Sample,
        ..wanted
    };
    let from = self::from(kind, text, wanted);
    let fetched = source::fetch(ctx, &from).await?;
    let may_read = source::may_read(ctx)?;
    ctx.files(move |files| {
        let made = from_source(files, &from, &fetched, &may_read).map_err(refused)?;
        add_code_mock(files, &made, Some(from), environment)
    })
    .await
}

pub(super) async fn make_from_spec(
    ctx: &Ctx,
    given: Value,
    wanted: Wanted,
    environment: Option<String>,
) -> Result<String, ApiError> {
    let root = ctx.space()?.root.clone();
    let (path, fetched) = match spec(&root, &given)? {
        Spec::File(path) => (path, None),
        Spec::Link(link) => {
            let bytes = download(ctx, &link).await?;
            (link, Some(bytes))
        }
        Spec::Content(bytes) => (String::new(), Some(bytes)),
    };
    if fetched.is_none() {
        source::remember(ctx, &[source_path(&root, &path)])?;
    }
    let may_read = source::may_read(ctx)?;
    ctx.files(move |files| {
        let root = files.root().to_owned();
        let is_file = fetched.is_none();
        let text = if is_file {
            stored_path(&root, &source_path(&root, &path))
        } else {
            path.clone()
        };
        // Pasted text has nowhere to be read from again.
        let wanted = Wanted {
            sync: wanted.sync && !text.is_empty(),
            ..wanted
        };
        let from = self::from(MockSourceKind::Spec, text, wanted);
        let made = match &fetched {
            Some(bytes) => from_spec(&root, bytes, None, &from),
            None => from_source(files, &from, &Fetched::Nothing, &may_read),
        };
        let made = made.map_err(refused)?;
        let from = (!from.source.is_empty()).then_some(from);
        add_code_mock(files, &made, from, environment)
    })
    .await
}

/// An empty code mock with one address to edit.
pub(super) async fn make_blank(ctx: &Ctx, environment: Option<String>) -> Result<String, ApiError> {
    ctx.files(move |files| {
        let mut doc = new_code_mock(files, "Mock JavaScript", environment);
        write_made(&mut doc, BLANK, None);
        files.add(Doc::Mock(Box::new(doc)), &Place::default())
    })
    .await
}

/// Imports every mock in `postman/mocks`. Returns mock IDs and what could not be converted.
pub(super) async fn import_postman(
    ctx: &Ctx,
    path: String,
) -> Result<(Vec<String>, Vec<String>), ApiError> {
    ctx.files(move |files| {
        let dir = source_path(files.root(), path.trim());
        let found = postman_mocks(&dir).map_err(|error| refused(error.message))?;
        let (mut added, mut warnings) = (vec![], vec![]);
        for one in found {
            let (id, lost) = add_postman(files, one)?;
            added.push(id);
            warnings.extend(lost);
        }
        Ok((added, warnings))
    })
    .await
}

pub(super) fn mock_doc(files: &Workspace, id: &str) -> Result<(MockDoc, String), StoreError> {
    let entry = files.get(id)?;
    match entry.doc.as_ref() {
        Doc::Mock(doc) if entry.problem.is_none() => {
            Ok((doc.as_ref().clone(), entry.revision.clone()))
        }
        Doc::Mock(_) => Err(refused(
            "the mock's file is broken, so it cannot be edited yet",
        )),
        _ => Err(refused("this is not a mock")),
    }
}

/// Converts an example mock into code. Scenarios and faults stay.
pub(super) async fn to_code(ctx: &Ctx, mock: String) -> Result<Vec<String>, ApiError> {
    ctx.files(move |files| {
        let (mut doc, revision) = mock_doc(files, &mock)?;
        if doc.answers == MockAnswers::Code {
            return Ok(vec![]);
        }
        let Some(collection) = doc.collection.clone() else {
            return Err(refused(
                "the mock has no collection selected, so there is nothing to turn into code",
            ));
        };
        let wanted = Wanted {
            mode: MockMode::Static,
            sync: true,
        };
        let from = self::from(MockSourceKind::Collection, collection, wanted);
        // The source is a workspace collection; no other file is read.
        let made = from_source(files, &from, &Fetched::Nothing, &|_| false).map_err(refused)?;
        doc.answers = MockAnswers::Code;
        doc.from = Some(from);
        apply_made(&mut doc, &made);
        for scenario in &mut doc.scenarios {
            scenario.code.get_or_insert_with(|| made.main.clone());
        }
        let pinned = doc.scenarios.iter().filter(|one| !one.pins.is_empty());
        let warnings = pinned
            .map(|one| format!("scenario «{}» pins examples; code ignores pins", one.name))
            .collect();
        files.save(&mock, Doc::Mock(Box::new(doc)), Some(&revision))?;
        Ok(warnings)
    })
    .await
}

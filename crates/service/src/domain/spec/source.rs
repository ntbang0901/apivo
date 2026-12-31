//! Reading a specification: from where, whether this machine may, and as which collection.

use std::{
    io,
    path::{Path, PathBuf},
};

use apivo_exchange::Beside;
use apivo_shared::import::{
    Stop, environment_variables,
    gather::{self, ImportSource},
    plan::Plan,
    saved_address,
};
use apivo_store::Tree;
use serde_json::{Map, Value};
use url::Url;

use crate::{ApiError, ctx::Ctx, domain::import};

/// Addresses and outside files this machine's user chose. Another person's collection file cannot
/// make the app read or call anything.
const TRUSTED: &str = "specs.trusted";

pub(crate) enum Source {
    Address(Url),
    /// The path, and whether it is inside the workspace folder.
    File(PathBuf, bool),
}

/// Where `source`, as written in a collection or typed by the user, points.
pub(crate) fn locate(root: &Path, source: &str) -> Result<Source, ApiError> {
    let text = source.trim().trim_matches(['"', '\'']);
    if text.starts_with("http://") || text.starts_with("https://") {
        let url = Url::parse(text).map_err(|_| ApiError::invalid("this is not a valid address"))?;
        return Ok(Source::Address(url));
    }
    if text.is_empty() {
        return Err(ApiError::invalid("choose a specification file or address"));
    }
    let typed = match text.strip_prefix("~/") {
        Some(rest) => std::env::home_dir().unwrap_or_default().join(rest),
        None => PathBuf::from(text),
    };
    let path = root.join(typed);
    let real = path.canonicalize().map_err(|_| {
        ApiError::not_found(format!(
            "there is no file at {text}; choose the specification again"
        ))
    })?;
    let root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    let inside = real.starts_with(&root);
    Ok(Source::File(real, inside))
}

/// How a source is written into the collection, and whether something secret was left out.
pub(crate) fn written(root: &Path, source: &Source) -> (String, bool) {
    match source {
        Source::Address(url) => saved_address(url.clone()),
        Source::File(path, inside) => {
            let root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
            let text = match (inside, path.strip_prefix(&root)) {
                (true, Ok(rest)) => rest
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/"),
                _ => path.to_string_lossy().into_owned(),
            };
            (text, false)
        }
    }
}

/// The name a trusted source is remembered under.
fn key(source: &Source) -> String {
    match source {
        Source::Address(url) => saved_address(url.clone()).0,
        Source::File(path, _) => path.to_string_lossy().into_owned(),
    }
}

fn chosen(ctx: &Ctx) -> Result<Vec<String>, ApiError> {
    let saved = ctx.db().state("", TRUSTED)?;
    Ok(saved
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default())
}

pub(crate) fn trust(ctx: &Ctx, source: &Source) -> Result<(), ApiError> {
    let mut known = chosen(ctx)?;
    let name = key(source);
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
        _ => chosen(ctx)?.contains(&key(source)),
    })
}

/// Referenced files beside a specification file, none outside its folder.
struct Folder(PathBuf);

impl Beside for Folder {
    fn read(&self, reference: &str) -> io::Result<Vec<u8>> {
        let real = self.0.join(reference).canonicalize()?;
        if !real.starts_with(&self.0) {
            let message = format!("{reference} is outside the folder of the specification");
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, message));
        }
        std::fs::read(real)
    }
}

/// What the file reads as now, without building the collection.
pub(crate) fn fingerprint(path: &Path) -> Option<String> {
    let folder = Folder(path.parent()?.to_owned());
    apivo_spec::fingerprint(&std::fs::read(path).ok()?, &folder)
}

/// The collection a fresh import of the document gives, with the options used the first time.
pub(crate) async fn fresh(
    ctx: &Ctx,
    source: &Source,
    options: Map<String, Value>,
) -> Result<Tree, ApiError> {
    let given = match source {
        Source::Address(url) => ImportSource::Text {
            text: url.to_string(),
            branch: None,
            folder: None,
        },
        Source::File(path, _) => ImportSource::Path {
            path: path.to_string_lossy().into_owned(),
        },
    };
    let stop = std::sync::Arc::new(Stop::default());
    let connect = || import::downloader(ctx);
    let gathered = gather::gather(&connect, vec![given], &stop).await?;
    let space = ctx.space()?.id.clone();
    let names = ctx.files(|files| Ok(environment_variables(files))).await?;
    tokio::task::spawn_blocking(move || {
        let plan = Plan::read(space, names, gathered, None, &stop)?;
        let is_spec = |id: &str| matches!(id, "openapi" | "swagger");
        let found = plan
            .rows
            .iter()
            .find(|row| row.format.is_some_and(|format| is_spec(format.id())));
        let row = found.or(plan.rows.first());
        let problem = |message: &str| ApiError::refused(message.to_owned());
        let row = row.ok_or_else(|| problem("there is nothing to read at this place"))?;
        if let Err(error) = &row.outcome {
            return Err(problem(&error.message));
        }
        if !row.format.is_some_and(|format| is_spec(format.id())) {
            return Err(problem("this is not an OpenAPI or Swagger document"));
        }
        let row = match options.is_empty() {
            true => None,
            false => Some(plan.reread(&row.id, options)?),
        };
        let outcome = match &row {
            Some(row) => &row.outcome,
            None => {
                &found
                    .ok_or_else(|| problem("there is nothing to read at this place"))?
                    .outcome
            }
        };
        let bundle = outcome.as_ref().map_err(|error| problem(&error.message))?;
        let tree = bundle.collections.first().cloned();
        tree.ok_or_else(|| problem("the specification has no request"))
    })
    .await?
}

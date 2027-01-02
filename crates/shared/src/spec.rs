//! Reading the specification a collection came from, and the collection as it is compared. The app
//! and the command line both do it, so a drift the app shows is the drift a pipeline reports.

use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use apivo_exchange::Beside;
use apivo_store::{Doc, Tree, Workspace};
use serde_json::{Map, Value};
use url::Url;

use crate::{
    Error,
    import::{
        Stop, diagnose,
        gather::{self, Connect, ImportSource},
        plan::Plan,
        saved_address,
    },
};

pub enum Source {
    Address(Url),
    /// The path, and whether it is inside the workspace folder.
    File(PathBuf, bool),
}

/// Whether a path is on another computer. On Windows merely looking at one signs the user in there,
/// so a path the user did not choose must not get as far as [`locate`].
pub fn is_share(source: &str) -> bool {
    let text = bare(source);
    // Either slash may come first, and what follows `~/` replaces the home folder when absolute.
    let mut start = text.strip_prefix("~/").unwrap_or(text).chars();
    let mut is_slash = || matches!(start.next(), Some('/' | '\\'));
    is_slash() && is_slash()
}

/// A path copied from a terminal or file manager often comes in quotes.
fn bare(source: &str) -> &str {
    source.trim().trim_matches(['"', '\''])
}

/// Where `source`, as written in a collection or typed by the user, points.
pub fn locate(root: &Path, source: &str) -> Result<Source, Error> {
    let text = bare(source);
    if text.starts_with("http://") || text.starts_with("https://") {
        let url = Url::parse(text).map_err(|_| Error::invalid("this is not a valid address"))?;
        return Ok(Source::Address(url));
    }
    if text.is_empty() {
        return Err(Error::invalid("choose a specification file or address"));
    }
    let typed = match text.strip_prefix("~/") {
        Some(rest) => std::env::home_dir().unwrap_or_default().join(rest),
        None => PathBuf::from(text),
    };
    let path = root.join(typed);
    let real = path.canonicalize().map_err(|_| {
        Error::not_found(format!(
            "there is no file at {text}; choose the specification again"
        ))
    })?;
    let root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    let inside = real.starts_with(&root);
    Ok(Source::File(real, inside))
}

/// How a source is written into the collection, and whether something secret was left out.
pub fn written(root: &Path, source: &Source) -> (String, bool) {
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

impl Source {
    /// The name a source the user trusts is remembered under.
    pub fn key(&self) -> String {
        match self {
            Self::Address(url) => saved_address(url.clone()).0,
            Self::File(path, _) => path.to_string_lossy().into_owned(),
        }
    }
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
pub fn fingerprint(path: &Path) -> Option<String> {
    let folder = Folder(path.parent()?.to_owned());
    apivo_spec::fingerprint(&std::fs::read(path).ok()?, &folder)
}

/// The collection a fresh import of the document gives, with the options used the first time.
/// `names` are the environment variables of the workspace, which an import must not reuse.
pub async fn fresh(
    connect: &Connect<'_>,
    names: std::collections::BTreeSet<String>,
    source: &Source,
    options: Map<String, Value>,
) -> Result<Tree, Error> {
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
    let stop = Arc::new(Stop::default());
    let gathered = gather::gather(connect, vec![given], &stop).await?;
    tokio::task::spawn_blocking(move || {
        let plan = Plan::read(String::new(), names, gathered, None, &stop)?;
        collection_of(&plan, options)
    })
    .await?
}

fn collection_of(plan: &Plan, options: Map<String, Value>) -> Result<Tree, Error> {
    let found = plan.rows.iter().find(|row| row.is_spec());
    let row = found.or(plan.rows.first());
    let row = row.ok_or_else(|| Error::refused("there is nothing to read at this place"))?;
    let other = || Error::refused("this is not an OpenAPI or Swagger document");
    match &row.outcome {
        // The list of what an import can read would only mislead here.
        Err(error) if diagnose::is_unrecognized(error) => return Err(other()),
        Err(error) => return Err(Error::refused(error.message.clone())),
        Ok(_) if !row.is_spec() => return Err(other()),
        Ok(_) => {}
    }
    let again = match options.is_empty() {
        true => None,
        false => Some(plan.reread(&row.id, options)?),
    };
    let outcome = &again.as_ref().map_or(&**row, |again| again).outcome;
    let bundle = outcome.as_ref();
    let bundle = bundle.map_err(|error| Error::refused(error.message.clone()))?;
    let tree = bundle.collections.first().cloned();
    tree.ok_or_else(|| Error::refused("the specification has no request"))
}

/// A collection as it can be compared, with the revision of each of its items. Links follow their
/// original, and a file that cannot be read is left alone.
pub fn read_collection(
    files: &Workspace,
    id: &str,
) -> Result<(Tree, HashMap<String, String>), Error> {
    let mut tree = files.tree(id)?;
    if !matches!(tree.doc.as_ref(), Doc::Collection(_)) {
        return Err(Error::refused("this is not a collection"));
    }
    comparable(files, &mut tree);
    let mut revisions = HashMap::new();
    tree.visit(&mut |one| {
        if let Ok(entry) = files.get(&one.id) {
            revisions.insert(one.id.clone(), entry.revision.clone());
        }
    });
    Ok((tree, revisions))
}

fn comparable(files: &Workspace, tree: &mut Tree) {
    tree.children.retain(|child| {
        let problem = files
            .get(&child.id)
            .is_ok_and(|entry| entry.problem.is_some());
        let linked = matches!(child.doc.as_ref(), Doc::Request(doc) if doc.link.is_some());
        !problem && !linked
    });
    tree.children
        .iter_mut()
        .for_each(|child| comparable(files, child));
}

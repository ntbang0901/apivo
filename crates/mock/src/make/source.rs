//! Generates code again from the source recorded in the mock, and tells whether the current code was edited by hand.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use s1post_exchange::Beside;
use s1post_model::Collection;
use s1post_spec::{ApiOperation, operations};
use s1post_store::{
    MockDoc, MockFrom, MockHelper, MockSourceKind, Workspace, collection_from_model,
};

use super::{Made, Origin, Table, code_hash, collection_operations, make, table, tree_operations};

/// Source files larger than this are not read.
const LARGEST: u64 = 64 << 20;
const HELPER: &str = "rest";

pub fn is_link(source: &str) -> bool {
    source.starts_with("http://") || source.starts_with("https://")
}

/// The path recorded in the mock: relative means relative to the workspace folder.
pub fn source_path(root: &Path, source: &str) -> PathBuf {
    match (source.strip_prefix("~/"), std::env::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => root.join(source),
    }
}

/// The path to record in the mock: a file inside the workspace is recorded relative, so it still reads after a pull on another machine.
pub fn stored_path(root: &Path, path: &Path) -> String {
    let full = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    let kept = full.strip_prefix(&root).unwrap_or(&full);
    kept.to_string_lossy().into_owned()
}

/// Whether this file outside the workspace may be read. The given path is the real one, with links resolved.
pub type MayRead<'a> = &'a dyn Fn(&Path) -> bool;

/// A mock may come from someone else's repository, and generated code carries the file's content. So a file outside
/// the workspace is only read when the user of this machine has allowed it.
pub(super) fn allowed(root: &Path, path: &Path, may_read: MayRead<'_>) -> Result<(), String> {
    let shown = path.display();
    let real = path
        .canonicalize()
        .map_err(|_| format!("the file {shown} can no longer be read"))?;
    let inside = root.canonicalize().is_ok_and(|root| real.starts_with(root));
    if inside || may_read(&real) {
        return Ok(());
    }
    Err(format!(
        "the file {shown} is outside the workspace and reading it has not been allowed on this machine"
    ))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    let shown = path.display();
    let meta = fs::metadata(path).map_err(|_| format!("the file {shown} can no longer be read"))?;
    if !meta.is_file() || meta.len() > LARGEST {
        return Err(format!("{shown} is not a file, or is larger than 64 MB"));
    }
    fs::read(path).map_err(|error| format!("could not read {shown}: {error}"))
}

/// Reads a file the specification refers to, without leaving `limit`.
struct Folder {
    dir: PathBuf,
    limit: PathBuf,
}

impl Beside for Folder {
    fn read(&self, reference: &str) -> io::Result<Vec<u8>> {
        let path = self.dir.join(reference).canonicalize()?;
        if !path.starts_with(&self.limit) {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        read(&path).map_err(io::Error::other)
    }
}

/// What may be read next to a specification: the whole workspace when the file is in it, otherwise the file's folder.
fn beside(root: &Path, file: &Path) -> Folder {
    let full = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let dir = full(file.parent().unwrap_or(root));
    let root = full(root);
    let limit = if dir.starts_with(&root) {
        root
    } else {
        dir.clone()
    };
    Folder { dir, limit }
}

struct Alone;

impl Beside for Alone {
    fn read(&self, _: &str) -> io::Result<Vec<u8>> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}

/// Code from a specification already read. An empty `file` means the content was pasted or fetched from a link.
pub fn from_spec(
    root: &Path,
    bytes: &[u8],
    file: Option<&Path>,
    from: &MockFrom,
) -> Result<Made, String> {
    let described = match file {
        Some(file) => operations(bytes, &beside(root, file)),
        None => operations(bytes, &Alone),
    };
    let described = described.map_err(|error| error.message)?;
    if described.operations.is_empty() {
        return Err("the API description declares no operations".into());
    }
    let title = if described.title.is_empty() {
        "API description".into()
    } else {
        described.title
    };
    Ok(make(
        &title,
        Origin::Operations(&described.operations),
        from.mode,
    ))
}

fn from_files(root: &Path, from: &MockFrom, may_read: MayRead<'_>) -> Result<Made, String> {
    let tables: Vec<Table> = from
        .source
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let path = source_path(root, line);
            let name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let is_json = path
                .extension()
                .is_some_and(|end| end.eq_ignore_ascii_case("json"));
            allowed(root, &path, may_read)?;
            table(&name, &read(&path)?, is_json)
        })
        .collect::<Result<_, _>>()?;
    if tables.is_empty() {
        return Err("no data file has been chosen".into());
    }
    let names: Vec<&str> = tables.iter().map(|one| one.name.as_str()).collect();
    let noun = if names.len() == 1 { "table" } else { "tables" };
    let title = format!("{noun} {}", names.join(", "));
    let name = tables[0].name.clone();
    Ok(from_tables(&title, name, &tables, from))
}

fn from_tables(title: &str, name: String, tables: &[Table], from: &MockFrom) -> Made {
    let made = make(title, Origin::Tables(tables), from.mode);
    Made { name, ..made }
}

/// The name and operations of a Postman collection file.
fn from_file(path: &Path) -> Result<(String, Vec<ApiOperation>), String> {
    let collection = Collection::parse(&read(path)?)
        .map_err(|error| format!("could not read the collection {}: {error}", path.display()))?;
    let tree = collection_from_model(&collection);
    Ok((collection.name, tree_operations(&tree)))
}

/// The part of the source the caller reads, because it is slow or needs something this crate does not have.
#[derive(Debug)]
pub enum Fetched {
    Nothing,
    /// A document fetched from a link.
    Document(Vec<u8>),
    /// The tables of the dataset called `name`.
    Tables {
        name: String,
        tables: Vec<Table>,
    },
}

/// Generates code from `from`.
pub fn from_source(
    files: &Workspace,
    from: &MockFrom,
    fetched: &Fetched,
    may_read: MayRead<'_>,
) -> Result<Made, String> {
    let root = files.root();
    match from.kind {
        MockSourceKind::Collection => {
            let (name, operations) = match files.get(&from.source) {
                Ok(entry) => (
                    entry.doc.name().to_owned(),
                    collection_operations(files, &from.source),
                ),
                // Not an ID in the workspace means a collection file, as when generating from the command line.
                Err(_) => {
                    let path = source_path(root, &from.source);
                    if !path.is_file() {
                        return Err("the mock's source collection no longer exists".into());
                    }
                    allowed(root, &path, may_read)?;
                    from_file(&path)?
                }
            };
            if operations.is_empty() {
                return Err("the source collection has no requests yet".into());
            }
            let title = format!("collection “{name}”");
            let made = make(&title, Origin::Operations(&operations), from.mode);
            Ok(Made { name, ..made })
        }
        MockSourceKind::Spec => match fetched {
            Fetched::Document(bytes) => from_spec(root, bytes, None, from),
            _ if from.source.is_empty() || is_link(&from.source) => {
                Err("the source document has not been fetched".into())
            }
            _ => {
                let path = source_path(root, &from.source);
                allowed(root, &path, may_read)?;
                from_spec(root, &read(&path)?, Some(&path), from)
            }
        },
        MockSourceKind::Rows => from_files(root, from, may_read),
        MockSourceKind::Dataset => match fetched {
            Fetched::Tables { name, tables } => {
                let title = format!("dataset “{name}”");
                Ok(from_tables(&title, name.clone(), tables, from))
            }
            _ => Err("the source dataset has not been read".into()),
        },
        MockSourceKind::Sample => Ok(make("Shopping cart", Origin::Cart, from.mode)),
    }
}

/// The mark of the two generated files as they are in the mock now.
fn current_hash(doc: &MockDoc) -> String {
    let main = doc.default_scenario().and_then(|one| one.code.as_deref());
    let helpers = doc.helpers.iter().flatten();
    let rest = helpers
        .filter(|one| one.name == HELPER)
        .map(|one| one.code.as_str())
        .next();
    code_hash(main.unwrap_or_default(), rest.unwrap_or_default())
}

/// The source compared with the current code.
#[derive(Debug, PartialEq, Eq)]
pub enum Freshness {
    /// The source has not changed since the last generation.
    Current,
    /// The source changed and nobody edited the code.
    Untouched,
    /// The source changed and the code was edited by hand too.
    Edited,
}

pub fn freshness(doc: &MockDoc, made: &Made) -> Freshness {
    let known = doc.from.as_ref().map_or("", |from| from.hash.as_str());
    let new = made.hash();
    let now = current_hash(doc);
    if new == known || new == now {
        Freshness::Current
    } else if now == known {
        Freshness::Untouched
    } else {
        Freshness::Edited
    }
}

/// Puts the generated code into the default scenario and `lib/rest.js`. Other scenarios stay.
pub fn apply(doc: &mut MockDoc, made: &Made) {
    write(doc, &made.main, Some(&made.rest));
    if let Some(from) = &mut doc.from {
        from.hash = made.hash();
    }
}

/// Puts code into the default scenario, and `lib/rest.js` when given.
pub fn write(doc: &mut MockDoc, main: &str, rest: Option<&str>) {
    let name = doc.default_scenario().map(|one| one.name.clone());
    if let Some(scenario) = doc
        .scenarios
        .iter_mut()
        .find(|one| Some(&one.name) == name.as_ref())
    {
        scenario.code = Some(main.to_owned());
    }
    let Some(rest) = rest else { return };
    let helpers = doc.helpers.get_or_insert_default();
    match helpers.iter_mut().find(|one| one.name == HELPER) {
        Some(helper) => rest.clone_into(&mut helper.code),
        None => helpers.push(MockHelper {
            name: HELPER.into(),
            code: rest.into(),
        }),
    }
}

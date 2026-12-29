//! Reading and writing single files.

use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use super::{Problem, StoreError, yaml_errors};
use crate::{
    CollectionDoc, DatasetDoc, Doc, EnvironmentDoc, FolderDoc, GrpcDoc, Kind, LinkPart, MockDoc,
    RequestDoc, WebSocketDoc, compact,
};

/// The head of a file, which the tree needs, read separately so it does not depend on the kind of
/// item.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Head {
    kind: Option<String>,
    id: Option<String>,
    order: Option<i64>,
}

/// The keys of `Head`, which are not the user's unknown keys.
const HEAD_KEYS: [&str; 3] = ["kind", "id", "order"];

pub(super) struct Loaded {
    pub id: Option<String>,
    pub order: Option<i64>,
    pub doc: Doc,
}

/// `place` is the kind inferred from where the file sits. A file inside a collection needs its
/// `kind` key checked.
pub(super) fn decode(place: Kind, bytes: &[u8]) -> Result<Loaded, Problem> {
    let text = std::str::from_utf8(bytes).map_err(|_| Problem {
        message: "the file is not UTF-8 text".into(),
        line: None,
        column: None,
    })?;
    let head: Head = parse(text)?;
    let kind = match head.kind.as_deref() {
        Some(name) if place.is_item() => item_kind(name).ok_or_else(|| Problem {
            message: format!("this app version cannot open the kind \"{name}\""),
            line: None,
            column: None,
        })?,
        _ if place.is_item() => Kind::Request,
        _ => place,
    };
    let mut doc = match kind {
        Kind::Collection => Doc::Collection(parse::<CollectionDoc>(text)?),
        Kind::Folder => Doc::Folder(parse::<FolderDoc>(text)?),
        Kind::Request => Doc::Request(Box::new(parse::<RequestDoc>(text)?)),
        Kind::Environment => Doc::Environment(parse::<EnvironmentDoc>(text)?),
        Kind::Dataset => Doc::Dataset(Box::new(parse::<DatasetDoc>(text)?)),
        Kind::WebSocket => Doc::WebSocket(Box::new(parse::<WebSocketDoc>(text)?)),
        Kind::Grpc => Doc::Grpc(Box::new(parse::<GrpcDoc>(text)?)),
        Kind::Mock => Doc::Mock(Box::new(parse::<MockDoc>(text)?)),
    };
    for key in HEAD_KEYS {
        doc.extra_mut().shift_remove(key);
    }
    if let Doc::Request(doc) = &mut doc {
        // A part the user wrote into the file counts as written here, even if `own` forgot to list
        // it.
        doc.claim_differences(&[&RequestDoc::default()]);
        doc.link = doc.link.take().filter(|link| !link.to.trim().is_empty());
    }
    Ok(Loaded {
        id: head.id.filter(|id| !id.trim().is_empty()),
        order: head.order,
        doc,
    })
}

/// Kind of a leaf file in a collection, by its `kind` key.
fn item_kind(name: &str) -> Option<Kind> {
    let kind: Option<Kind> = serde_json::from_value(Value::from(name)).ok();
    kind.filter(|kind| kind.is_item())
}

/// Kind of an unreadable file, guessed from the `kind:` line that can still be read. That way a
/// half-broken file, say one with Git conflict markers, still shows its real kind.
pub(super) fn readable_kind(place: Kind, bytes: &[u8]) -> Kind {
    if !place.is_item() {
        return place;
    }
    let text = String::from_utf8_lossy(bytes);
    let written = text.lines().find_map(|line| line.strip_prefix("kind:"));
    let name = written.map(|name| name.trim().trim_matches(['"', '\'']));
    name.and_then(item_kind).unwrap_or(Kind::Request)
}

/// ID of an unreadable file, from the `id:` line that can still be read. `None` when a Git conflict
/// left two different ones.
pub(super) fn readable_id(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    let mut written = text.lines().filter_map(|line| line.strip_prefix("id:"));
    let first = written.next()?;
    let id = first.trim().trim_matches(['"', '\'']);
    let is_plain = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    (is_plain && written.all(|other| other == first)).then(|| id.to_owned())
}

pub(crate) fn parse<T: DeserializeOwned>(text: &str) -> Result<T, Problem> {
    serde_saphyr::from_str(text).map_err(|error| {
        if let Some(problem) = conflict(text) {
            return problem;
        }
        let place = error.location();
        let whole = error.to_string();
        let first = whole.lines().next().unwrap_or_default();
        // Drop the "error: line 1 column 7:" part, since line and column have their own place.
        let reason = first
            .strip_prefix("error: line ")
            .and_then(|rest| rest.split_once(": "))
            .map_or(first, |(_, reason)| reason);
        // Advice for people writing code, not for people fixing a file.
        let reason = reason
            .split_once(", set DuplicateKeyPolicy")
            .map_or(reason, |(reason, _)| reason);
        Problem {
            message: hint(text, place.map(|at| at.line())).unwrap_or_else(|| {
                yaml_errors::explain(reason, place.map(|at| (at.line(), at.column())))
            }),
            line: place.map(|at| at.line()),
            column: place.map(|at| at.column()),
        }
    })
}

/// With Git markers still in the file, say so plainly instead of the baffling syntax error they
/// cause.
fn conflict(text: &str) -> Option<Problem> {
    let marked = |mark| text.lines().position(|line| line.starts_with(mark));
    let start = marked("<<<<<<< ")?;
    marked(">>>>>>> ")?;
    Some(Problem {
        message: "the file has a Git conflict: keep one version, then delete the marker lines \
            (<<<<<<<, =======, >>>>>>>)"
            .into(),
        line: u64::try_from(start + 1).ok(),
        column: Some(1),
    })
}

const OPENING: &str = "{{";

/// The most common hand-editing mistake: YAML reads an unquoted `{{` as an object.
fn hint(text: &str, line: Option<u64>) -> Option<String> {
    let at = usize::try_from(line?).ok()?.checked_sub(1)?;
    let (_, value) = text.lines().nth(at)?.split_once(':')?;
    value
        .trim_start()
        .starts_with(OPENING)
        .then(|| format!("a value starting with {OPENING} must be quoted"))
}

/// The YAML text of a dataset file, or what is wrong with it.
pub(super) fn dataset_in(text: &str) -> Result<DatasetDoc, Problem> {
    parse(text)
}

/// File content: kind, ID and name first for readability, the rest in declaration order.
pub(super) fn encode(id: &str, order: i64, doc: &Doc) -> Result<String, StoreError> {
    if let Doc::Dataset(doc) = doc
        && let Some(problem) = doc.name_clash()
    {
        return Err(StoreError::Refused(problem));
    }
    let mut written = without_secrets(doc);
    // The code lives in the `.js` files next to it.
    if let Doc::Mock(mock) = &mut written {
        mock.helpers = None;
        mock.scenarios.iter_mut().for_each(|one| one.code = None);
    }
    let Value::Object(mut rest) = compact::to_value(&written).map_err(unwritable)? else {
        return Err(StoreError::Refused("the item has no content".into()));
    };
    if let Doc::Request(doc) = doc
        && let Some(link) = &doc.link
    {
        let followed = LinkPart::ALL.iter().filter(|part| !link.own.contains(part));
        for key in followed.flat_map(|part| part.keys()) {
            rest.shift_remove(*key);
        }
    }
    let mut map = Map::new();
    for key in ["kind", "name"] {
        if let Some(value) = rest.shift_remove(key) {
            map.insert(key.into(), value);
        }
        if key == "kind" {
            map.insert("id".into(), id.into());
        }
    }
    map.insert("order".into(), order.into());
    map.extend(rest);
    to_yaml(&map)
}

/// [`decode`] for places outside the tree: ID, order and content.
pub(crate) fn read_item(
    place: Kind,
    bytes: &[u8],
) -> Result<(Option<String>, Option<i64>, Doc), Problem> {
    let loaded = decode(place, bytes)?;
    Ok((loaded.id, loaded.order, loaded.doc))
}

/// [`encode`] for places outside the tree.
pub(crate) fn item_text(id: &str, order: i64, doc: &Doc) -> Result<String, StoreError> {
    encode(id, order, doc)
}

/// The content as in the file, without the keys a user does not edit.
pub fn as_yaml(doc: &Doc) -> Result<String, StoreError> {
    let Value::Object(mut map) = compact::to_value(&without_secrets(doc)).map_err(unwritable)?
    else {
        return Ok(String::new());
    };
    map.shift_remove("kind");
    to_yaml(&map)
}

/// The last line of defense: secret values must not end up in a file, even if the caller forgets.
fn without_secrets(doc: &Doc) -> Doc {
    let mut doc = doc.clone();
    let variables = match &mut doc {
        Doc::Collection(doc) => &mut doc.variables,
        Doc::Environment(doc) => &mut doc.variables,
        Doc::Folder(_)
        | Doc::Request(_)
        | Doc::Dataset(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Mock(_) => {
            return doc;
        }
    };
    for variable in variables.iter_mut().filter(|variable| variable.secret) {
        if variable.vault_item().is_none() {
            variable.value = None;
        }
    }
    doc
}

pub(super) fn to_yaml<T: Serialize>(value: &T) -> Result<String, StoreError> {
    serde_saphyr::to_string(value).map_err(unwritable)
}

pub(super) fn unwritable(error: impl std::fmt::Display) -> StoreError {
    StoreError::Refused(format!("could not write as YAML: {error}"))
}

pub(super) fn read(path: &Path) -> Result<Vec<u8>, StoreError> {
    fs::read(path).map_err(at(path))
}

/// A hidden, unused name for something half written in `dir`. It is skipped when the workspace is
/// read.
pub(super) fn draft(dir: &Path) -> PathBuf {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(".s1post-{}-{number}.tmp", process::id()))
}

/// Writes to a temporary file then renames, so a power cut does not leave a truncated file.
pub fn write(path: &Path, text: &str) -> Result<(), StoreError> {
    let draft = prepare(path, text, Flush::Now)?;
    fs::rename(&draft, path).map_err(|source| {
        let _ = fs::remove_file(&draft);
        at(path)(source)
    })
}

/// When the text is certainly on disk and no longer in the drive's cache.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Flush {
    Now,
    /// Write every file, then call [`flush`] once. On macOS forcing the drive to flush its cache
    /// takes about 5 ms and cannot run in parallel, so doing it per file takes half a minute for a
    /// few thousand files.
    Later,
}

/// The macOS `O_SYNC` flag: writes straight to the drive, but does not force it to flush its cache.
#[cfg(target_os = "macos")]
const WRITE_THROUGH: i32 = 0x80;

/// Forces the drive to flush its cache, including every file written with [`Flush::Later`].
pub(super) fn flush(path: &Path) -> Result<(), StoreError> {
    let file = open_to_flush(path).map_err(at(path))?;
    file.sync_all().map_err(at(path))
}

/// Windows only flushes a file that is open for writing.
fn open_to_flush(path: &Path) -> io::Result<fs::File> {
    let mut options = fs::File::options();
    options.read(true).write(cfg!(windows)).open(path)
}

/// Hands the file to the drive, which may still hold it in its cache until [`flush`]. A file that is
/// gone or cannot be opened is skipped.
pub(super) fn hand_over(path: &Path) -> Result<(), StoreError> {
    let Ok(file) = open_to_flush(path) else {
        return Ok(());
    };
    #[cfg(unix)]
    return rustix::fs::fsync(&file).map_err(|error| at(path)(error.into()));
    #[cfg(not(unix))]
    return file.sync_all().map_err(at(path));
}

/// Writes new content to a temporary file next to `path`, without touching `path`.
pub(super) fn prepare(path: &Path, text: &str, when: Flush) -> Result<PathBuf, StoreError> {
    prepare_bytes(path, text.as_bytes(), when)
}

pub(super) fn prepare_bytes(path: &Path, bytes: &[u8], when: Flush) -> Result<PathBuf, StoreError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    make_dir(dir)?;
    let draft = draft(dir);
    let save = || {
        let mut options = fs::File::options();
        options.write(true).create(true).truncate(true);
        #[cfg(target_os = "macos")]
        if when == Flush::Later {
            std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, WRITE_THROUGH);
        }
        let mut file = options.open(&draft)?;
        io::Write::write_all(&mut file, bytes)?;
        if let Ok(meta) = fs::metadata(path) {
            // A file with its own permissions keeps them.
            fs::set_permissions(&draft, meta.permissions())?;
            // Only wait for the disk when there is old content to lose. Waiting for new files too
            // would make importing a large collection take tens of seconds.
            if when == Flush::Now || cfg!(not(target_os = "macos")) {
                file.sync_all()?;
            }
        }
        Ok(())
    };
    match save() {
        Ok(()) => Ok(draft),
        Err(source) => {
            let _ = fs::remove_file(&draft);
            Err(at(path)(source))
        }
    }
}

/// Deletes a file or folder for good.
pub(super) fn discard(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

pub(super) fn make_dir(path: &Path) -> Result<(), StoreError> {
    fs::create_dir_all(path).map_err(at(path))
}

/// Moves a file or folder, even to another drive.
pub(super) fn relocate(from: &Path, to: &Path) -> Result<(), StoreError> {
    if let Some(dir) = to.parent() {
        make_dir(dir)?;
    }
    match fs::rename(from, to) {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            copy(from, to).map_err(at(to))?;
            discard(from).map_err(at(from))
        }
        result => result.map_err(at(from)),
    }
}

pub(super) fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if !from.is_dir() {
        return fs::copy(from, to).map(drop);
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        copy(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

pub(super) fn at(path: &Path) -> impl FnOnce(io::Error) -> StoreError {
    let path = PathBuf::from(path);
    move |source| StoreError::Io { path, source }
}

/// A mark that shows content changed. Only compared within one run of the app, so it needs no
/// stable hash.
pub(super) fn revision(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

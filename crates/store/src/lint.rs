//! Checks the whole workspace folder: broken files, unknown keys, duplicate IDs, references to
//! things that are gone, file names that do not carry over to other machines. Reads straight from
//! disk, so the command line can use it too.

mod references;

use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::Path,
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::{
    Doc, EARLIER_MANIFEST, Kind, MANIFEST, Manifest, Parsed, Problem, SPEC_KEY, StoreError,
    Workspace, id_from, is_manifest_path, kind_of, manifest_in, new_id, parse_file,
    workspace::{is_portable, parse, slug, write_atomically},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum FindingCode {
    /// The file cannot be read: bad YAML, wrong data type, not UTF-8.
    Broken,
    /// Git conflict markers are still there.
    ConflictMarkers,
    UnknownKey,
    DuplicateId,
    /// Points to an item, file or vault item that is gone.
    MissingReference,
    /// A file name that cannot be used on another operating system.
    BadFileName,
    DuplicateVariable,
    /// A copy made by iCloud, Dropbox or another sync tool when two machines edited at once.
    SyncCopy,
    /// A secret variable has a value in the file.
    SecretInFile,
    /// A manifest under the earlier name, beside the one in use.
    LeftoverFile,
}

/// A fix the app can make itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Fix {
    /// Give the later file a new ID.
    NewId,
    Rename {
        to: String,
    },
    DropKey {
        key: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// Relative to the workspace folder, with `/`.
    pub path: String,
    #[ts(type = "number | null")]
    pub line: Option<u64>,
    #[ts(type = "number | null")]
    pub column: Option<u64>,
    pub code: FindingCode,
    /// A message for the user.
    pub message: String,
    pub fix: Option<Fix>,
}

/// Keys the app writes into the manifest besides the fields of [`Manifest`].
const MANIFEST_KEYS: [&str; 2] = ["environment", "look"];

/// Where dataset data files live.
const DATA_FILES: &str = "datasets/files/";

struct Item {
    path: String,
    text: String,
    parsed: Parsed,
    kind: Kind,
}

/// A folder or file inside the part the app manages.
struct Found {
    path: String,
    is_dir: bool,
}

/// `vault` is the names of this machine's vault items; `None` skips checking vault references.
pub fn lint(root: &Path, vault: Option<&[String]>) -> Vec<Finding> {
    let mut findings = vec![];
    let mut files = vec![];
    let manifest_name = manifest_in(root);
    for name in [manifest_name, "globals.yaml"] {
        if root.join(name).is_file() {
            files.push(Found {
                path: name.to_owned(),
                is_dir: false,
            });
        }
    }
    for name in Workspace::ITEM_PATHS {
        walk(root, name, &mut files);
    }
    let mut items = vec![];
    for found in files.iter().filter(|found| !found.is_dir) {
        let Ok(bytes) = fs::read(root.join(&found.path)) else {
            continue;
        };
        if found.path == manifest_name {
            manifest(&found.path, &bytes, &mut findings);
        } else if let Some(kind) = kind_of(&found.path) {
            match read_item(&found.path, kind, &bytes) {
                Ok(item) => items.push(item),
                Err(finding) => findings.push(finding),
            }
        }
    }
    if manifest_name == MANIFEST && root.join(EARLIER_MANIFEST).is_file() {
        let message =
            format!("this file is left over and not used: {MANIFEST} is the workspace file");
        findings.push(finding(
            EARLIER_MANIFEST,
            FindingCode::LeftoverFile,
            message,
        ));
    }
    names(&files, &mut findings);
    for item in &items {
        inside_item(item, &mut findings);
    }
    let ids = duplicates(&items, &mut findings);
    references::check(root, &items, &ids, vault, &mut findings);
    findings.sort_by(|a, b| (&a.path, a.line).cmp(&(&b.path, b.line)));
    findings
}

/// Checks just the one file being edited. References and IDs need the whole workspace, so they are
/// not checked here.
pub fn lint_text(path: &str, text: &str) -> Vec<Finding> {
    let mut findings = vec![];
    let bytes = text.as_bytes();
    if is_manifest_path(path) {
        manifest(path, bytes, &mut findings);
    } else if let Some(kind) = kind_of(path) {
        match read_item(path, kind, bytes) {
            Ok(item) => inside_item(&item, &mut findings),
            Err(finding) => findings.push(finding),
        }
    } else if (path.ends_with(".yaml") || path.ends_with(".yml"))
        && let Err(problem) = parse::<Value>(text)
    {
        findings.push(broken(path, bytes, problem));
    }
    findings
}

fn read_item(path: &str, kind: Kind, bytes: &[u8]) -> Result<Item, Finding> {
    match parse_file(kind, bytes) {
        Ok(parsed) => Ok(Item {
            path: path.to_owned(),
            text: String::from_utf8_lossy(bytes).into_owned(),
            // Where the file sits only says it is an item; the file itself says which kind.
            kind: parsed.doc.kind(),
            parsed,
        }),
        Err(problem) => Err(broken(path, bytes, problem)),
    }
}

/// What can be known from reading a single file.
fn inside_item(item: &Item, findings: &mut Vec<Finding>) {
    let extra = item.parsed.doc.extra();
    // The app's own record of a specification: dropping it as a typo would unlink the collection.
    let known: &[&str] = match &item.parsed.doc {
        Doc::Request(_) | Doc::Collection(_) => &[SPEC_KEY],
        _ => &[],
    };
    unknown_keys(&item.path, &item.text, extra, known, findings);
    variables(item, findings);
    if let Doc::Dataset(doc) = &item.parsed.doc
        && let Some(clash) = doc.name_clash()
    {
        let message = format!("{clash}. The app can save this dataset once that is fixed");
        findings.push(finding(&item.path, FindingCode::Broken, message));
    }
}

/// In the same order the workspace reader goes: the description file, the files, then the
/// subfolders.
fn walk(root: &Path, dir: &str, found: &mut Vec<Found>) {
    let Ok(entries) = fs::read_dir(root.join(dir)) else {
        return;
    };
    let mut inside: Vec<(bool, bool, String)> = entries
        .flatten()
        .filter_map(|entry| {
            let kind = entry.file_type().ok()?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_head = matches!(name.as_str(), "collection.yaml" | "folder.yaml");
            (!name.starts_with('.') && !kind.is_symlink()).then_some((
                kind.is_dir(),
                !is_head,
                name,
            ))
        })
        .collect();
    // The name without its extension comes first, so "x.yaml" is before "x 2.yaml".
    inside.sort_by_cached_key(|(is_dir, not_head, name)| {
        let stem = name.strip_suffix(".yaml").unwrap_or(name).to_owned();
        (*is_dir, *not_head, stem)
    });
    for (is_dir, _, name) in inside {
        let path = format!("{dir}/{name}");
        found.push(Found {
            path: path.clone(),
            is_dir,
        });
        if is_dir {
            walk(root, &path, found);
        }
    }
}

fn finding(path: &str, code: FindingCode, message: impl Into<String>) -> Finding {
    Finding {
        path: path.to_owned(),
        line: None,
        column: None,
        code,
        message: message.into(),
        fix: None,
    }
}

/// First matching line, counted from 1.
fn line_of(text: &str, is_it: impl Fn(&str) -> bool) -> Option<u64> {
    u64::try_from(text.lines().position(is_it)? + 1).ok()
}

/// The ways a key can be written at the start of a line.
fn heads(key: &str) -> [String; 3] {
    [
        format!("{key}:"),
        format!("\"{key}\":"),
        format!("'{key}':"),
    ]
}

/// Line of a top-level key, counted from 1.
fn line_of_key(text: &str, key: &str) -> Option<u64> {
    let heads = heads(key);
    line_of(text, |line| heads.iter().any(|head| line.starts_with(head)))
}

/// Line declaring the variable `name` for the `nth` time, counted from 0. A variable name can also
/// appear in another variable's value or description, so it has to be where names are written.
fn line_of_variable(text: &str, name: &str, nth: usize) -> Option<u64> {
    let is_name = |line: &str| {
        // Without indentation it is the name of the environment or collection itself.
        let line = line.strip_prefix([' ', '-']).unwrap_or_default();
        let line = line.trim_start_matches([' ', '-']);
        let value = line.strip_prefix("name:").map(str::trim);
        value.is_some_and(|value| value.trim_matches(['"', '\'']) == name)
    };
    let mut found = text.lines().enumerate().filter(|(_, line)| is_name(line));
    u64::try_from(found.nth(nth)?.0 + 1).ok()
}

fn broken(path: &str, bytes: &[u8], problem: Problem) -> Finding {
    let text = String::from_utf8_lossy(bytes);
    let marker = text.lines().position(|line| line.starts_with("<<<<<<<"));
    if let Some(at) = marker {
        return Finding {
            line: u64::try_from(at + 1).ok(),
            ..finding(
                path,
                FindingCode::ConflictMarkers,
                "Git <<<<<<< markers are still here. Resolve them in the Git panel, or edit by \
                    hand and delete the markers",
            )
        };
    }
    Finding {
        line: problem.line,
        column: problem.column,
        ..finding(path, FindingCode::Broken, problem.message)
    }
}

fn manifest(path: &str, bytes: &[u8], findings: &mut Vec<Finding>) {
    let text = String::from_utf8_lossy(bytes);
    match parse::<Manifest>(&text) {
        Ok(manifest) => unknown_keys(path, &text, &manifest.extra, &MANIFEST_KEYS, findings),
        Err(problem) => findings.push(broken(path, bytes, problem)),
    }
}

/// A key starting with `x-` was added by the user on purpose.
fn unknown_keys(
    path: &str,
    text: &str,
    extra: &Map<String, Value>,
    known: &[&str],
    findings: &mut Vec<Finding>,
) {
    for key in extra.keys() {
        if key.starts_with("x-") || known.contains(&key.as_str()) {
            continue;
        }
        let message = format!("unknown key \"{key}\", possibly a typo");
        findings.push(Finding {
            line: line_of_key(text, key),
            fix: Some(Fix::DropKey { key: key.clone() }),
            ..finding(path, FindingCode::UnknownKey, message)
        });
    }
}

fn variables(item: &Item, findings: &mut Vec<Finding>) {
    let list = match &item.parsed.doc {
        Doc::Environment(doc) => &doc.variables,
        Doc::Collection(doc) => &doc.variables,
        Doc::Folder(_)
        | Doc::Request(_)
        | Doc::Dataset(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Mock(_) => {
            return;
        }
    };
    let mut seen = BTreeMap::new();
    for variable in list {
        let is_secret_written = variable.secret
            && variable.vault_item().is_none()
            && variable
                .value
                .as_ref()
                .is_some_and(|value| *value != Value::String(String::new()));
        if is_secret_written {
            let message = format!(
                "secret variable \"{}\" has a value in the file. Delete the value line, then \
                    enter the value in the app",
                variable.name
            );
            findings.push(Finding {
                line: line_of_variable(&item.text, &variable.name, 0),
                ..finding(&item.path, FindingCode::SecretInFile, message)
            });
        }
        if variable.enabled {
            *seen.entry(variable.name.as_str()).or_insert(0) += 1;
        }
    }
    for (name, times) in seen
        .into_iter()
        .filter(|(name, times)| *times > 1 && !name.is_empty())
    {
        let message = format!(
            "variable \"{name}\" is declared {times} times; only one row takes \
            effect"
        );
        findings.push(Finding {
            line: line_of_variable(&item.text, name, 1),
            ..finding(&item.path, FindingCode::DuplicateVariable, message)
        });
    }
}

/// Returns every ID in use and reports files reusing the ID of an earlier file.
fn duplicates(items: &[Item], findings: &mut Vec<Finding>) -> HashMap<String, Kind> {
    let mut first: HashMap<String, &Item> = HashMap::new();
    let mut ids = HashMap::new();
    for item in items {
        let written = item
            .parsed
            .id
            .as_ref()
            .filter(|_| item.path != "globals.yaml");
        let Some(id) = written else {
            let id = match item.path.as_str() {
                "globals.yaml" => crate::GLOBALS.to_owned(),
                path => id_from(path),
            };
            ids.insert(id, item.kind);
            continue;
        };
        ids.insert(id.clone(), item.kind);
        match first.get(id.as_str()) {
            None => drop(first.insert(id.clone(), item)),
            Some(other) => {
                let message = format!(
                    "shares an ID with {}, usually because a file was copied by hand",
                    other.path
                );
                findings.push(Finding {
                    line: line_of_key(&item.text, "id"),
                    fix: Some(Fix::NewId),
                    ..finding(&item.path, FindingCode::DuplicateId, message)
                });
            }
        }
    }
    ids
}

/// Names sync tools give a copy when two machines edit one file.
fn is_sync_copy(stem: &str, siblings: &[&str]) -> bool {
    let lower = stem.to_lowercase();
    if ["conflicted copy", "(conflict", "sync-conflict", "xung đột"]
        .iter()
        .any(|mark| lower.contains(mark))
    {
        return true;
    }
    // iCloud Drive adds " 2", " 3" next to the original. The app never names files with spaces.
    stem.rsplit_once(' ').is_some_and(|(original, number)| {
        number.parse::<u32>().is_ok_and(|number| number > 1) && siblings.contains(&original)
    })
}

fn names(files: &[Found], findings: &mut Vec<Finding>) {
    let split = |path: &str| {
        let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
        (dir.to_owned(), name.to_owned())
    };
    let mut folders: BTreeMap<String, Vec<(String, bool)>> = BTreeMap::new();
    for found in files {
        let (dir, name) = split(&found.path);
        folders.entry(dir).or_default().push((name, found.is_dir));
    }
    for (dir, names) in folders {
        let stems: Vec<&str> = names
            .iter()
            .map(|(name, _)| name.strip_suffix(".yaml").unwrap_or(name))
            .collect();
        let mut seen: HashMap<String, &str> = HashMap::new();
        for (name, is_dir) in &names {
            let path = if dir.is_empty() {
                name.clone()
            } else {
                format!("{dir}/{name}")
            };
            let stem = name.strip_suffix(".yaml").unwrap_or(name);
            if !is_dir && is_sync_copy(stem, &stems) {
                let message = "this looks like a copy a sync tool made when two machines edited \
                    at once. Compare it with the original, then delete one";
                findings.push(finding(&path, FindingCode::SyncCopy, message));
                continue;
            }
            let clash = seen.insert(name.to_lowercase(), name);
            let message = match clash {
                Some(other) => {
                    format!("same name as {other} on macOS and Windows, which ignore letter case")
                }
                None if !is_portable(name) => "Windows cannot use this name".to_owned(),
                None => continue,
            };
            let end = if name.ends_with(".yaml") { ".yaml" } else { "" };
            let base = slug(stem);
            let taken: Vec<String> = names.iter().map(|(name, _)| name.to_lowercase()).collect();
            let free = std::iter::once(format!("{base}{end}"))
                .chain((2..100).map(|number| format!("{base}-{number}{end}")))
                .find(|free| !taken.contains(free) && is_portable(free));
            findings.push(Finding {
                // A dataset refers to data files by path, so renaming one alone breaks the source.
                fix: free
                    .filter(|_| !path.starts_with(DATA_FILES))
                    .map(|to| Fix::Rename { to }),
                ..finding(&path, FindingCode::BadFileName, message)
            });
        }
    }
}

/// Applies a fix [`lint`] suggested to the file `path`, relative to the workspace folder.
pub fn apply_fix(root: &Path, path: &str, fix: &Fix) -> Result<(), StoreError> {
    let full = root.join(path);
    let read = || {
        fs::read_to_string(&full).map_err(|source| StoreError::Io {
            path: full.clone(),
            source,
        })
    };
    match fix {
        Fix::NewId => write_atomically(&full, &with_id(&read()?, &new_id())),
        Fix::DropKey { key } => {
            let text = without_key(&read()?, key);
            if let Some(kind) = kind_of(path) {
                // Removing by line can go wrong with unusual writing styles, so make sure the file
                // still reads.
                parse_file(kind, text.as_bytes()).map_err(|_| {
                    StoreError::Refused(
                        "this key cannot be removed safely; edit the file by hand".into(),
                    )
                })?;
            }
            write_atomically(&full, &text)
        }
        Fix::Rename { to } => {
            let target = full.with_file_name(to);
            if to.contains(['/', '\\']) || target.exists() {
                return Err(StoreError::Refused(format!(
                    "a file named {to} already exists"
                )));
            }
            fs::rename(&full, &target).map_err(|source| StoreError::Io { path: full, source })
        }
    }
}

/// Replaces the top-level `id:` line, leaving everything else, comments included.
fn with_id(text: &str, id: &str) -> String {
    let line = format!("id: {id}\n");
    let mut out = String::new();
    let mut done = false;
    for old in text.split_inclusive('\n') {
        if !done && old.starts_with("id:") {
            out.push_str(&line);
            done = true;
        } else {
            out.push_str(old);
        }
    }
    if !done {
        out.insert_str(0, &line);
    }
    out
}

/// Removes a top-level key and every line that belongs to it.
fn without_key(text: &str, key: &str) -> String {
    let heads = heads(key);
    let mut inside = false;
    text.split_inclusive('\n')
        .filter(|line| {
            if heads.iter().any(|head| line.starts_with(head)) {
                inside = true;
            } else if inside {
                // Indented lines, list lines and blank lines still belong to the key.
                inside = line.starts_with([' ', '\t', '-']) || line.trim().is_empty();
            }
            !inside
        })
        .collect()
}

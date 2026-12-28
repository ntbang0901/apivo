//! The `.js` files next to `mock.yaml`: one per scenario, shared files in `lib/`.

use std::{
    collections::HashSet,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use super::{StoreError, disk, load::Stamp};
use crate::{Doc, MockAnswers, MockDoc, MockHelper, MockScenario};

pub(super) const LIB: &str = "lib";
const EXTENSION: &str = "js";

/// A scenario file name that fits in a header and does not point outside the folder.
pub fn is_mock_scenario(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_".contains(&byte))
}

/// Name of a `lib/<name>.js` file the app shows and edits.
pub fn is_mock_helper(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
}

/// Real files and folders in `dir`. Symlinks are skipped: the mock folder may come from git, so no
/// path may lead the app to read or write outside the workspace.
fn entries(dir: &Path) -> impl Iterator<Item = (fs::DirEntry, fs::FileType)> {
    let is_real = fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir());
    let found = is_real.then(|| fs::read_dir(dir).ok()).flatten();
    let found = found.into_iter().flatten().filter_map(Result::ok);
    found.filter_map(|entry| {
        let kind = entry.file_type().ok()?;
        Some((entry, kind))
    })
}

/// Regular `.js` files in `dir` with valid names, by name.
fn scripts(dir: &Path, is_named_well: fn(&str) -> bool) -> Vec<(String, PathBuf)> {
    let mut found: Vec<(String, PathBuf)> = entries(dir)
        .filter(|(_, kind)| kind.is_file())
        .filter_map(|(entry, _)| {
            let path = entry.path();
            let name = path.file_stem()?.to_str()?.to_owned();
            let is_script = path.extension().is_some_and(|end| end == EXTENSION);
            (is_script && is_named_well(&name)).then_some((name, path))
        })
        .collect();
    found.sort();
    found
}

fn all_scripts(home: &Path) -> impl Iterator<Item = PathBuf> {
    let lib = scripts(&home.join(LIB), is_mock_helper);
    let own = scripts(home, is_mock_scenario).into_iter();
    own.chain(lib).map(|(_, path)| path)
}

/// A file with its length and modification time, enough to know it changed.
pub type SeenFile = (PathBuf, u64, SystemTime);

fn walk(dir: &Path, found: &mut Vec<SeenFile>) {
    for (entry, kind) in entries(dir) {
        let path = entry.path();
        let name = entry.file_name();
        if name == "node_modules" || name.to_string_lossy().starts_with('.') {
            continue;
        }
        if kind.is_dir() {
            walk(&path, found);
            continue;
        }
        let extension = path.extension().and_then(|end| end.to_str());
        if kind.is_file()
            && extension.is_some_and(|end| ["js", "json", "csv"].contains(&end))
            && let Ok(meta) = entry.metadata()
        {
            let changed = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            found.push((path, meta.len(), changed));
        }
    }
}

/// Files the mock code can read with `require` that are not in the document: data, files shared
/// between mocks, and `.js` files with unusual names or places.
pub fn mock_files_at_run(home: &Path) -> Vec<SeenFile> {
    let mut found = vec![];
    walk(home, &mut found);
    walk(&home.with_file_name("_lib"), &mut found);
    let known: HashSet<PathBuf> = all_scripts(home).collect();
    found.retain(|(path, ..)| !known.contains(path));
    found.sort();
    found
}

/// Files in `mocks/_lib`, shared by every mock next to `home`.
pub fn shared_mock_files(home: &Path) -> Vec<PathBuf> {
    let found = mock_files_at_run(home).into_iter().map(|(path, ..)| path);
    found.filter(|path| !path.starts_with(home)).collect()
}

/// Copies into a duplicate's folder the files the code reads at run time that the document does not
/// carry, such as `data/`. Without them `require` fails in the copy.
pub fn carry_mock_files(from: &Path, to: &Path) -> io::Result<()> {
    for (path, ..) in mock_files_at_run(from) {
        let Ok(inside) = path.strip_prefix(from) else {
            continue;
        };
        let target = to.join(inside);
        if let Some(dir) = target.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::copy(&path, &target)?;
    }
    Ok(())
}

/// Every real `.js`, `.json`, `.csv` file under `home`.
pub(super) fn every_file(home: &Path) -> Vec<PathBuf> {
    let mut found = vec![];
    walk(home, &mut found);
    found.into_iter().map(|(path, ..)| path).collect()
}

/// Change mark of the whole mock folder, so the next read does not miss a `.js` file just edited.
pub(super) fn stamp(yaml: &Path) -> Stamp {
    let meta = fs::metadata(yaml).ok()?;
    let mut latest = meta.modified().ok()?;
    let mut hasher = DefaultHasher::new();
    meta.len().hash(&mut hasher);
    let home = yaml.parent()?;
    for path in all_scripts(home) {
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        path.hash(&mut hasher);
        meta.len().hash(&mut hasher);
        let changed = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        changed.hash(&mut hasher);
        latest = latest.max(changed);
    }
    for (path, len, changed) in mock_files_at_run(home) {
        (path, len, changed).hash(&mut hasher);
        latest = latest.max(changed);
    }
    Some((latest, hasher.finish()))
}

/// What tells that a mock changed: `mock.yaml`, then each `.js` file.
pub(super) fn combined(yaml: &Path, mut bytes: Vec<u8>) -> Vec<u8> {
    let Some(home) = yaml.parent() else {
        return bytes;
    };
    for path in all_scripts(home) {
        let name = path.strip_prefix(home).unwrap_or(&path);
        let content = fs::read(&path).unwrap_or_default();
        bytes.push(0);
        bytes.extend_from_slice(name.to_string_lossy().as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(&content.len().to_le_bytes());
        bytes.extend_from_slice(&content);
    }
    for (path, len, changed) in mock_files_at_run(home) {
        bytes.extend_from_slice(format!("\0{}\0{len}\0{changed:?}", path.display()).as_bytes());
    }
    bytes
}

/// Attaches code read from the folder to a mock that answers with code. A `.js` file not yet
/// declared becomes a scenario. Files that are not UTF-8 and symlinks are left `null`, so they are
/// never overwritten.
pub(super) fn fill(doc: &mut MockDoc, home: &Path) {
    if doc.answers != MockAnswers::Code {
        return;
    }
    let read = |path: &Path| {
        let is_real = fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file());
        is_real.then(|| fs::read_to_string(path).ok()).flatten()
    };
    for scenario in &mut doc.scenarios {
        scenario.code = is_mock_scenario(&scenario.name)
            .then(|| read(&home.join(&scenario.name).with_extension(EXTENSION)))
            .flatten();
    }
    for (name, path) in scripts(home, is_mock_scenario) {
        if !doc.scenarios.iter().any(|one| one.name == name) {
            doc.scenarios.push(MockScenario {
                code: read(&path),
                name,
                ..MockScenario::default()
            });
        }
    }
    let helpers = scripts(&home.join(LIB), is_mock_helper)
        .into_iter()
        .filter_map(|(name, path)| {
            Some(MockHelper {
                name,
                code: read(&path)?,
            })
        });
    doc.helpers = Some(helpers.collect());
}

/// The `.js` files of a mock, with paths relative to its folder.
pub(super) fn texts(doc: &Doc) -> Result<Vec<(PathBuf, &str)>, StoreError> {
    let Doc::Mock(doc) = doc else {
        return Ok(vec![]);
    };
    let mut files = vec![];
    for scenario in &doc.scenarios {
        if let Some(code) = &scenario.code {
            if !is_mock_scenario(&scenario.name) {
                return Err(StoreError::Refused(format!(
                    "scenario name \"{}\" may only use lowercase letters, digits, - and _",
                    scenario.name
                )));
            }
            let file = Path::new(&scenario.name).with_extension(EXTENSION);
            files.push((file, code.as_str()));
        }
    }
    for helper in doc.helpers.iter().flatten() {
        if !is_mock_helper(&helper.name) {
            return Err(StoreError::Refused(format!(
                "shared file name \"{}\" may only use unaccented letters, digits, - and _",
                helper.name
            )));
        }
        let file = Path::new(LIB).join(&helper.name).with_extension(EXTENSION);
        files.push((file, helper.code.as_str()));
    }
    Ok(files)
}

/// The `.js` files to write so the folder matches `doc`: only those that differ from what is there.
pub(super) fn changed<'a>(
    home: &Path,
    doc: &'a Doc,
) -> Result<Vec<(PathBuf, &'a str)>, StoreError> {
    let mut files = texts(doc)?;
    files.retain(|(file, code)| {
        fs::read(home.join(file)).map_or(true, |old| old != code.as_bytes())
    });
    let lib = home.join(LIB);
    if fs::symlink_metadata(&lib).is_ok_and(|meta| meta.is_symlink())
        && files.iter().any(|(file, _)| file.starts_with(LIB))
    {
        let message = format!(
            "{} is a symlink, so the app does not write to it",
            lib.display()
        );
        return Err(StoreError::Refused(message));
    }
    Ok(files
        .into_iter()
        .map(|(file, code)| (home.join(file), code))
        .collect())
}

/// Files of scenarios and `lib` entries removed from the mock. Only files that were in `old` are
/// deleted.
pub(super) fn dropped(home: &Path, old: &Doc, new: &Doc) -> Vec<PathBuf> {
    let (Doc::Mock(old), Doc::Mock(new)) = (old, new) else {
        return vec![];
    };
    let mut gone = vec![];
    for scenario in old.scenarios.iter().filter(|one| one.code.is_some()) {
        if !new.scenarios.iter().any(|one| one.name == scenario.name) {
            gone.push(home.join(&scenario.name).with_extension(EXTENSION));
        }
    }
    if let (Some(old), Some(new)) = (&old.helpers, &new.helpers) {
        for helper in old {
            if !new.iter().any(|one| one.name == helper.name) {
                gone.push(home.join(LIB).join(&helper.name).with_extension(EXTENSION));
            }
        }
    }
    gone
}

/// Writes the changed `.js` files. Call before writing `mock.yaml`, so stopping halfway loses no
/// code.
pub(super) fn write(home: &Path, doc: &Doc) -> Result<(), StoreError> {
    for (path, code) in changed(home, doc)? {
        disk::write(&path, code)?;
    }
    Ok(())
}

pub(super) fn remove(paths: &[PathBuf]) {
    for path in paths {
        // If it cannot be deleted, the file shows up again as a scenario, which the user sees and
        // can delete again.
        let _ = fs::remove_file(path);
    }
}

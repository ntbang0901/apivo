//! The files `apivo scan` has to check, and how to read them.

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result};
use apivo_git::Git;
use apivo_scan::Context;
use apivo_store::{EARLIER_SHARED_FILE, SHARED_FILE};

/// A larger file is data, not configuration or code.
const LIMIT: u64 = 10 * 1024 * 1024;
/// Folders produced by tools, skipped only when there is no Git to ask.
const GENERATED: [&str; 3] = [".git", "node_modules", "target"];
const CODE: [&str; 12] = [
    "c", "cs", "go", "java", "js", "jsx", "kt", "php", "py", "rs", "ts", "tsx",
];

pub enum Read {
    Text(Vec<u8>),
    /// Too large or not text.
    Skipped,
}

pub fn read(path: &Path) -> io::Result<Read> {
    let found = fs::symlink_metadata(path)?;
    // Git stores only a link's target, not what it points to.
    if !found.is_file() || found.len() > LIMIT {
        return Ok(Read::Skipped);
    }
    let bytes = fs::read(path)?;
    Ok(if bytes.contains(&0) {
        Read::Skipped
    } else {
        Read::Text(bytes)
    })
}

/// In a repo, the files that can get into a commit, because ignored files such as `.env` go nowhere.
pub fn under(dir: &Path) -> Result<Vec<PathBuf>> {
    let tracked = Git::repo_of(dir).and_then(|_| tracked(dir));
    // An empty list may mean the whole folder is ignored, and the user named it.
    let mut found = match tracked.filter(|files| !files.is_empty()) {
        Some(files) => files,
        None => every(dir)?,
    };
    // The ignore list holds only hashes, and hashes look like keys.
    found.retain(|path| {
        path.file_name()
            .is_some_and(|name| name != SHARED_FILE && name != EARLIER_SHARED_FILE)
    });
    found.sort();
    found.dedup();
    Ok(found)
}

fn tracked(dir: &Path) -> Option<Vec<PathBuf>> {
    let mut command = apivo_git::command();
    command.arg("-C").arg(dir).args([
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
    ]);
    let listed = command.output().ok().filter(|done| done.status.success())?;
    let names = listed.stdout.split(|&byte| byte == 0);
    let files = names.filter(|name| !name.is_empty());
    Some(
        files
            .map(|name| dir.join(String::from_utf8_lossy(name).as_ref()))
            // For a nested repo Git only names the folder.
            .filter(|path| !path.is_dir())
            .collect(),
    )
}

fn every(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut found = vec![];
    let mut left = vec![dir.to_owned()];
    while let Some(dir) = left.pop() {
        let context = || format!("cannot read {}", dir.display());
        for entry in fs::read_dir(&dir).with_context(context)? {
            let entry = entry.with_context(context)?;
            let kind = entry.file_type().with_context(context)?;
            if kind.is_file() {
                found.push(entry.path());
            } else if kind.is_dir() && GENERATED.iter().all(|name| entry.file_name() != *name) {
                left.push(entry.path());
            }
        }
    }
    Ok(found)
}

/// In source code, `token = getToken()` is not a secret.
pub fn context_of(extension: Option<&str>) -> Context<'static> {
    if extension.is_some_and(|extension| CODE.contains(&extension)) {
        Context::Code
    } else {
        Context::Text
    }
}

/// Line number of each occurrence of a value in a file.
pub struct Lines<'a> {
    text: &'a str,
    /// Where to search next for each value, so two places with one value do not point at one line.
    after: HashMap<String, usize>,
}

impl<'a> Lines<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            after: HashMap::new(),
        }
    }

    /// `None` when the file writes the value another way, such as with escapes.
    pub fn of(&mut self, value: &str) -> Option<usize> {
        let first = value.lines().next()?;
        let after = self.after.entry(first.to_owned()).or_default();
        let at = *after + self.text.get(*after..)?.find(first)?;
        *after = at + first.len();
        Some(self.text[..at].matches('\n').count() + 1)
    }
}

//! Where data files are kept in the workspace, shared by the app and the command line.

use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

use s1post_store::DatasetDoc;

use crate::sql;

/// Workspace folder that holds copied data files.
const KEPT: &str = "datasets/files";

/// Put a file into `datasets/files` and return its path relative to `root`. `place` returns `false` when the name
/// already belongs to different content, and is called again with a numbered name.
pub fn keep(
    root: &Path,
    name: &str,
    place: impl Fn(&Path) -> io::Result<bool>,
) -> io::Result<String> {
    let name = safe_name(name);
    let (stem, end) = match name.rsplit_once('.') {
        Some((stem, end)) => (stem, format!(".{end}")),
        None => (name.as_str(), String::new()),
    };
    fs::create_dir_all(root.join(KEPT))?;
    let mut number = 1;
    loop {
        let name = match number {
            1 => format!("{stem}{end}"),
            _ => format!("{stem}-{number}{end}"),
        };
        let path = format!("{KEPT}/{name}");
        if place(&root.join(&path))? {
            return Ok(path);
        }
        number += 1;
    }
}

/// Copy `from` into the workspace. A file with the same name but different content gets a number appended.
pub fn keep_copy(root: &Path, from: &Path, name: &str) -> io::Result<String> {
    keep(root, name, |target| copy_into(from, target))
}

/// `false` when `target` already holds different content. Used as the `place` of [`keep`].
pub fn copy_into(from: &Path, target: &Path) -> io::Result<bool> {
    if target.exists() {
        return same_content(from, target);
    }
    let mut into = match File::options().write(true).create_new(true).open(target) {
        Ok(into) => into,
        // A link pointing at a missing file: writing through it would write outside the workspace.
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(false),
        Err(error) => return Err(error),
    };
    let copied = File::open(from).and_then(|mut from| io::copy(&mut from, &mut into));
    if copied.is_err() {
        let _ = fs::remove_file(target);
    }
    copied.map(|_| true)
}

/// A bare file name that cannot lead out of its folder. The workspace travels through Git to other machines,
/// so the name has to open on Windows too.
pub fn safe_name(name: &str) -> String {
    let barred = |one: char| one.is_control() || "<>:\"/\\|?*".contains(one);
    let name = name.replace(barred, "-");
    let name = name.trim_start_matches('.').trim_end_matches(['.', ' ']);
    if name.is_empty() {
        return "du-lieu.csv".to_owned();
    }
    let stem = name.split('.').next().unwrap_or_default();
    // Windows reserves these names for devices, with or without an extension.
    let device = ["con", "prn", "aux", "nul"]
        .iter()
        .any(|one| stem.eq_ignore_ascii_case(one))
        || matches!(
            stem.to_ascii_lowercase().as_bytes(),
            [b'c', b'o', b'm', b'1'..=b'9'] | [b'l', b'p', b't', b'1'..=b'9']
        );
    if device {
        format!("_{name}")
    } else {
        name.to_owned()
    }
}

pub fn same_content(a: &Path, b: &Path) -> io::Result<bool> {
    if fs::metadata(a)?.len() != fs::metadata(b)?.len() {
        return Ok(false);
    }
    let (mut a, mut b) = (File::open(a)?, File::open(b)?);
    let (mut left, mut right) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    loop {
        let count = a.read(&mut left)?;
        if count == 0 {
            return Ok(true);
        }
        b.read_exact(&mut right[..count])?;
        if left[..count] != right[..count] {
            return Ok(false);
        }
    }
}

/// Rename the source with ID `source` and update the table name in the views. `doc` is unchanged on error.
pub fn rename_source(doc: &mut DatasetDoc, source: &str, name: &str) -> Result<(), String> {
    let mut renamed = doc.clone();
    let found = renamed.sources.iter_mut().find(|one| one.id == source);
    let found = found.ok_or("the dataset no longer has this source")?;
    let old = std::mem::replace(&mut found.name, name.to_owned());
    if let Some(problem) = renamed.name_clash() {
        return Err(problem);
    }
    for view in &mut renamed.views {
        view.query = sql::rename(&view.query, &old, name);
    }
    *doc = renamed;
    Ok(())
}

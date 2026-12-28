//! Data files of an old test suite, kept in the workspace's `data/` folder.

use std::{
    fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
};

/// Writes `text` to `root/path` without overwriting any file: when the name already holds different
/// content, a number is added. Returns the path used, and where the file is if it was just created.
pub fn add(root: &Path, path: &str, text: &str) -> io::Result<(String, Option<PathBuf>)> {
    let mut parts = Path::new(path).components();
    if !parts.all(|part| matches!(part, Component::Normal(_))) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let (stem, extension) = path.rsplit_once('.').unwrap_or((path, "csv"));
    let numbered = (2..1000).map(|number| format!("{stem}-{number}.{extension}"));
    for name in std::iter::once(path.to_owned()).chain(numbered) {
        let place = root.join(&name);
        match fs::read(&place) {
            // Same content means it is the file of an earlier import, so reuse it.
            Ok(old) if old == text.as_bytes() => return Ok((name, None)),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                create(&place, text)?;
                return Ok((name, Some(place)));
            }
            Err(error) => return Err(error),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn create(place: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = place.parent() {
        fs::create_dir_all(folder)?;
    }
    let written = fs::File::create_new(place)?.write_all(text.as_bytes());
    if written.is_err() {
        let _ = fs::remove_file(place);
    }
    written
}

/// Removes a created file, unless the user has edited it.
pub fn remove(place: &Path, text: &str) -> io::Result<()> {
    match fs::read(place) {
        Ok(now) if now == text.as_bytes() => {
            fs::remove_file(place)?;
            // This does nothing when the folder still has other files.
            if let Some(folder) = place.parent() {
                let _ = fs::remove_dir(folder);
            }
            Ok(())
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use tempfile::NamedTempFile;

use crate::{ApiError, domain::workspace::real};

/// Whether `path` is inside `folder`, also when the file does not exist yet or goes through a
/// symlink.
pub(super) fn is_inside(path: &Path, folder: &Path) -> bool {
    let there = path.ancestors().find(|one| one.exists());
    there.is_some_and(|one| real(one).starts_with(real(folder)))
}

/// If a file exists without consent to replace, returns their names and writes nothing.
pub(super) fn save(
    targets: &[(PathBuf, Vec<u8>)],
    overwrite: bool,
    private: bool,
) -> Result<Vec<String>, ApiError> {
    if !overwrite {
        let name = |path: &PathBuf| {
            let name = path.file_name().unwrap_or_default();
            name.to_string_lossy().into_owned()
        };
        let taken = targets.iter().filter(|(path, _)| path.exists());
        let clashes: Vec<String> = taken.map(|(path, _)| name(path)).collect();
        if !clashes.is_empty() {
            return Ok(clashes);
        }
    }
    // Writes everything to temporary files, then renames, so a failure midway loses no old file.
    let mut drafts = vec![];
    for (path, bytes) in targets {
        let failed = |error: io::Error| {
            ApiError::refused(format!("could not write {}: {error}", path.display()))
        };
        if path.is_dir() {
            return Err(ApiError::refused(format!(
                "{} is a directory; choose a file name",
                path.display()
            )));
        }
        let home = path.parent().filter(|home| !home.as_os_str().is_empty());
        let home = home.unwrap_or(Path::new("."));
        fs::create_dir_all(home).map_err(failed)?;
        let mut draft = NamedTempFile::new_in(home).map_err(failed)?;
        draft.write_all(bytes).map_err(failed)?;
        if !private {
            share(draft.as_file()).map_err(failed)?;
        }
        drafts.push((draft, path));
    }
    for (draft, path) in drafts {
        draft.persist(path).map_err(|error| {
            ApiError::refused(format!(
                "could not write {}: {}",
                path.display(),
                error.error
            ))
        })?;
    }
    Ok(vec![])
}

/// Temporary files are readable only by the owner, while exports are usually meant for others.
fn share(file: &fs::File) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o644))?;
    }
    #[cfg(not(unix))]
    let _ = file;
    Ok(())
}

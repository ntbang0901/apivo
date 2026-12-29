//! Finds, installs and removes the `s1post` link in command directories.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use s1post_core::{APP_NAME, COMMAND};

use crate::{ApiError, domain::workspace::real};

/// What the user types. The app only acts as the command when called by exactly this name.
pub(super) const NAME: &str = COMMAND;

pub(super) struct Shortcuts {
    pub program: PathBuf,
    /// Places it may be installed, preferred first.
    pub places: Vec<PathBuf>,
    /// Directories the terminal searches, in order.
    pub searched: Vec<PathBuf>,
}

pub(super) enum Owner {
    ThisApp,
    OtherApp(PathBuf),
    Someone,
}

impl Shortcuts {
    /// The command the terminal would run. A link outside searched places counts too, since the app
    /// put it there.
    pub fn found(&self) -> Option<(PathBuf, Owner)> {
        let look = |dir: &PathBuf| {
            let path = dir.join(NAME);
            self.owner(&path).map(|owner| (path, owner))
        };
        let is_ours = |(_, owner): &(PathBuf, Owner)| !matches!(owner, Owner::Someone);
        let mut placed = self.places.iter().filter_map(look).filter(is_ours);
        self.searched
            .iter()
            .find_map(look)
            .or_else(|| placed.next())
    }

    /// `None` when nothing runnable is there.
    fn owner(&self, path: &Path) -> Option<Owner> {
        if path.exists() && real(path) == real(&self.program) {
            return Some(Owner::ThisApp);
        }
        match fs::read_link(path) {
            Ok(target) if target.file_name() == self.program.file_name() => {
                Some(Owner::OtherApp(target))
            }
            _ => path.is_file().then_some(Owner::Someone),
        }
    }

    /// Where to install: preferably a place already searched that needs no password.
    pub fn best(&self) -> PathBuf {
        let is_free = |dir: &&PathBuf| !matches!(self.owner(&dir.join(NAME)), Some(Owner::Someone));
        let mut free = self.places.iter().filter(is_free);
        let at_hand = free
            .clone()
            .find(|dir| self.is_searched(dir) && is_writable(dir));
        let place = at_hand.or_else(|| free.next()).or(self.places.first());
        place.map(|dir| dir.join(NAME)).unwrap_or_default()
    }

    pub fn is_searched(&self, dir: &Path) -> bool {
        let wanted = real(dir);
        self.searched.iter().any(|one| real(one) == wanted)
    }

    pub fn install(&self) -> Result<(), ApiError> {
        if is_temporary(&self.program) {
            return Err(ApiError::refused(format!(
                "macOS is running the app from a temporary location. Drag {APP_NAME} into the Applications \
                              folder, open it again from there, then install"
            )));
        }
        let path = match self.found() {
            Some((_, Owner::ThisApp)) => return Ok(()),
            Some((path, Owner::OtherApp(_))) => path,
            Some((path, Owner::Someone)) => return Err(not_ours(&path)),
            None => self.best(),
        };
        link(&self.program, &path).map_err(|error| {
            let shown = path.display();
            ApiError::refused(format!("cannot install the command at {shown}: {error}"))
        })
    }

    pub fn remove(&self) -> Result<(), ApiError> {
        let Some((path, owner)) = self.found() else {
            return Ok(());
        };
        // The app's own program may also have this name.
        if matches!(owner, Owner::Someone) || !path.is_symlink() {
            return Err(not_ours(&path));
        }
        fs::remove_file(&path).map_err(|error| {
            let shown = path.display();
            ApiError::refused(format!("cannot remove {shown}: {error}"))
        })
    }
}

fn not_ours(path: &Path) -> ApiError {
    let shown = path.display();
    ApiError::refused(format!(
        "the app did not install the {COMMAND} command at {shown}, so it is left alone"
    ))
}

/// Replaces the old link in one step, so a command typed meanwhile does not miss it.
#[cfg(unix)]
pub(super) fn link(program: &Path, path: &Path) -> io::Result<()> {
    let dir = path.parent().unwrap_or(path);
    fs::create_dir_all(dir)?;
    let place = |fresh: &Path| std::os::unix::fs::symlink(program, fresh);
    let fresh = tempfile::Builder::new()
        .prefix(".s1post-")
        .make_in(dir, place)?;
    fresh.persist(path)?;
    Ok(())
}

#[cfg(not(unix))]
pub(super) fn link(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(unix)]
fn is_writable(dir: &Path) -> bool {
    rustix::fs::access(dir, rustix::fs::Access::WRITE_OK).is_ok()
}

#[cfg(not(unix))]
fn is_writable(_: &Path) -> bool {
    false
}

/// macOS runs a freshly downloaded app from a directory renamed on every launch, and an installer
/// disk gets ejected.
fn is_temporary(program: &Path) -> bool {
    program.starts_with("/Volumes") || program.iter().any(|part| part == "AppTranslocation")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_that_will_not_stay_there_is_not_linked() {
        for program in [
            "/Volumes/s1post/s1post.app/Contents/MacOS/s1post-app",
            "/private/var/folders/ab/T/AppTranslocation/1F/d/s1post.app/Contents/MacOS/s1post-app",
        ] {
            assert!(is_temporary(Path::new(program)), "{program}");
        }
        let settled = "/Applications/s1post.app/Contents/MacOS/s1post-app";
        assert!(!is_temporary(Path::new(settled)));
    }
}

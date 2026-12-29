//! Finds, installs and removes the `apivo` link in command directories.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use apivo_core::{APP_NAME, COMMAND, OLD_NAME};

use crate::{ApiError, domain::workspace::real};

/// What the user types. The app only acts as the command when called by exactly this name.
pub(super) const NAME: &str = COMMAND;
/// The desktop program before the rename, which links installed back then still point at.
const EARLIER_PROGRAM: &str = "s1post-app";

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

    /// Commands installed under the earlier name that lead to this app, or led to it before an
    /// update renamed its program.
    pub fn earlier(&self) -> Vec<PathBuf> {
        let is_ours = |path: &PathBuf| {
            let Ok(target) = fs::read_link(path) else {
                return false;
            };
            let renamed = target
                .file_name()
                .is_some_and(|name| name == EARLIER_PROGRAM);
            target == self.program
                || renamed && (!target.exists() || target.parent() == self.program.parent())
        };
        let places = self.places.iter().map(|dir| dir.join(OLD_NAME));
        places.filter(is_ours).collect()
    }

    /// Makes a command installed under the earlier name run this app again, since scripts may call
    /// it, and puts the current name beside it.
    pub fn follow_rename(&self) -> io::Result<()> {
        if is_temporary(&self.program) {
            return Ok(());
        }
        let follow = |old: PathBuf| {
            if fs::read_link(&old)? != self.program {
                link(&self.program, &old)?;
            }
            let current = old.with_file_name(NAME);
            if fs::symlink_metadata(&current).is_err() {
                link(&self.program, &current)?;
            }
            Ok(())
        };
        // One folder the app may no longer write to must not leave the others broken.
        let done: Vec<io::Result<()>> = self.earlier().into_iter().map(follow).collect();
        done.into_iter().collect()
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
        for old in self.earlier() {
            fs::remove_file(&old).map_err(|error| cannot_remove(&old, &error))?;
        }
        let Some((path, owner)) = self.found() else {
            return Ok(());
        };
        // The app's own program may also have this name.
        if matches!(owner, Owner::Someone) || !path.is_symlink() {
            return Err(not_ours(&path));
        }
        fs::remove_file(&path).map_err(|error| cannot_remove(&path, &error))
    }
}

fn cannot_remove(path: &Path, error: &io::Error) -> ApiError {
    let shown = path.display();
    ApiError::refused(format!("cannot remove {shown}: {error}"))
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
        .prefix(".apivo-")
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
            "/Volumes/apivo/apivo.app/Contents/MacOS/apivo-app",
            "/private/var/folders/ab/T/AppTranslocation/1F/d/apivo.app/Contents/MacOS/apivo-app",
        ] {
            assert!(is_temporary(Path::new(program)), "{program}");
        }
        let settled = "/Applications/apivo.app/Contents/MacOS/apivo-app";
        assert!(!is_temporary(Path::new(settled)));
    }

    #[cfg(unix)]
    #[test]
    fn a_command_installed_under_the_earlier_name_works_again_after_the_update() {
        let home = tempfile::tempdir().unwrap();
        let macos = home.path().join("apivo.app/Contents/MacOS");
        let bin = home.path().join("bin");
        fs::create_dir_all(&macos).unwrap();
        fs::create_dir_all(&bin).unwrap();
        let program = macos.join("apivo-app");
        fs::write(&program, "").unwrap();
        // The update removed the program the link points at.
        std::os::unix::fs::symlink(macos.join("s1post-app"), bin.join("s1post")).unwrap();
        let shortcuts = Shortcuts {
            program: program.clone(),
            places: vec![bin.clone()],
            searched: vec![bin.clone()],
        };

        shortcuts.follow_rename().unwrap();

        assert_eq!(fs::read_link(bin.join("s1post")).unwrap(), program);
        assert_eq!(fs::read_link(bin.join("apivo")).unwrap(), program);
        assert!(shortcuts.remove().is_ok());
        assert!(fs::symlink_metadata(bin.join("s1post")).is_err());
        assert!(fs::symlink_metadata(bin.join("apivo")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_written_does_not_leave_the_others_broken() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().unwrap();
        let (locked, open) = (home.path().join("locked"), home.path().join("open"));
        let program = home.path().join("apivo-app");
        fs::write(&program, "").unwrap();
        for dir in [&locked, &open] {
            fs::create_dir_all(dir).unwrap();
            std::os::unix::fs::symlink(home.path().join("s1post-app"), dir.join("s1post")).unwrap();
        }
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o500)).unwrap();
        let shortcuts = Shortcuts {
            program: program.clone(),
            places: vec![locked.clone(), open.clone()],
            searched: vec![],
        };

        let done = shortcuts.follow_rename();

        fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(done.is_err());
        assert_eq!(fs::read_link(open.join("apivo")).unwrap(), program);
        assert_eq!(fs::read_link(open.join("s1post")).unwrap(), program);
    }

    /// Someone's own script, or a link to another copy that is still there, is not the app's.
    #[cfg(unix)]
    #[test]
    fn other_commands_of_the_earlier_name_are_left_alone() {
        let home = tempfile::tempdir().unwrap();
        let (one, two) = (home.path().join("one"), home.path().join("two"));
        let kept = home.path().join("older/s1post-app");
        fs::create_dir_all(kept.parent().unwrap()).unwrap();
        fs::write(&kept, "").unwrap();
        fs::create_dir_all(&one).unwrap();
        fs::create_dir_all(&two).unwrap();
        fs::write(one.join("s1post"), "#!/bin/sh\n").unwrap();
        std::os::unix::fs::symlink(&kept, two.join("s1post")).unwrap();
        let shortcuts = Shortcuts {
            program: home.path().join("new/apivo-app"),
            places: vec![one.clone(), two.clone()],
            searched: vec![],
        };

        shortcuts.follow_rename().unwrap();

        assert_eq!(shortcuts.earlier(), Vec::<PathBuf>::new());
        assert_eq!(fs::read_link(two.join("s1post")).unwrap(), kept);
        assert!(!one.join("apivo").exists() && !two.join("apivo").exists());
    }
}

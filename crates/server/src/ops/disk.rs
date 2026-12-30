//! How much room is left, and how much the server takes.

use std::{fs, path::Path, sync::Arc};

/// Under this the owner is warned.
pub const LOW: u64 = 2 << 30;
/// Under this the server stops taking attached files and stops making backups by itself. Sync goes
/// on: what people typed matters more.
pub const FULL: u64 = 500 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Space {
    pub free: u64,
    pub total: u64,
}

/// `None` where the system cannot say.
#[cfg(unix)]
pub fn space(dir: &Path) -> Option<Space> {
    let stat = rustix::fs::statvfs(dir).ok()?;
    Some(Space {
        free: stat.f_bavail.saturating_mul(stat.f_frsize),
        total: stat.f_blocks.saturating_mul(stat.f_frsize),
    })
}

#[cfg(not(unix))]
pub fn space(_: &Path) -> Option<Space> {
    None
}

type Answer = dyn Fn(&Path) -> Option<Space> + Send + Sync;

/// Where free space is asked. Tests answer in its place.
#[derive(Clone)]
pub struct Disk(Arc<Answer>);

impl Default for Disk {
    fn default() -> Self {
        Self(Arc::new(space))
    }
}

impl Disk {
    pub fn answering(answer: impl Fn(&Path) -> Option<Space> + Send + Sync + 'static) -> Self {
        Self(Arc::new(answer))
    }

    pub fn space(&self, dir: &Path) -> Option<Space> {
        (self.0)(dir)
    }

    /// Whether `dir` is too full to take more.
    pub fn is_full(&self, dir: &Path) -> bool {
        self.space(dir).is_some_and(|space| space.free < FULL)
    }
}

/// Bytes of a file, or of everything under a folder. What cannot be read counts as nothing.
pub fn size_of(path: &Path) -> u64 {
    let Ok(found) = fs::symlink_metadata(path) else {
        return 0;
    };
    if !found.is_dir() {
        return found.len();
    }
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    entries.flatten().map(|entry| size_of(&entry.path())).sum()
}

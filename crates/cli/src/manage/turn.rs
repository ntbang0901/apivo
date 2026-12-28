//! When two commands edit one workspace the second waits for the first, because both read and then write.
//! Coding agents and scripts often run several commands at once.

use std::{
    env,
    fs::{File, OpenOptions, TryLockError},
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

use s1post_shared::workspace::real;

const STEP: Duration = Duration::from_millis(20);
/// Waiting longer than this tells the user what is being waited for.
const QUIET: Duration = Duration::from_secs(2);

/// The edit turn, released when this value is dropped.
pub struct Turn(#[expect(dead_code, reason = "holds the lock until dropped")] File);

/// `None` when the machine cannot lock files: the command still runs, only without queueing.
pub fn wait(root: &Path) -> Option<Turn> {
    let mut hasher = DefaultHasher::new();
    real(root).hash(&mut hasher);
    // Outside the workspace, so it never gets into Git.
    let path = env::temp_dir().join(format!("s1post-{:016x}.lock", hasher.finish()));
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(false);
    let file = options.open(path).ok()?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Some(Turn(file)),
            Err(TryLockError::Error(_)) => return None,
            Err(TryLockError::WouldBlock) if start.elapsed() < QUIET => sleep(STEP),
            Err(TryLockError::WouldBlock) => break,
        }
    }
    crate::note("Waiting for another command to finish editing this workspace");
    file.lock().ok()?;
    Some(Turn(file))
}

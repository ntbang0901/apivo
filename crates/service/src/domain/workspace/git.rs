//! A few quick questions about the repository holding a workspace.

use std::{path::Path, time::Duration};

use apivo_git::{Git, Limit};
use apivo_store::{MONITORS, Workspace};

const PATIENCE: Duration = Duration::from_secs(5);

/// Uncommitted files of the workspace.
pub(super) fn changes(root: &Path) -> Option<u32> {
    Git::repo_of(root)?;
    let limit = Limit {
        timeout: PATIENCE,
        stop: None,
    };
    let mut args = vec![
        "status",
        "--porcelain",
        "--untracked-files=all",
        "--",
        apivo_store::MANIFEST,
        apivo_store::EARLIER_MANIFEST,
        apivo_store::SHARED_FILE,
        apivo_store::EARLIER_SHARED_FILE,
        MONITORS,
    ];
    args.extend(Workspace::ITEM_PATHS);
    let out = Git::new(root).run(&args, limit).ok()?;
    u32::try_from(out.iter().filter(|byte| **byte == b'\n').count()).ok()
}

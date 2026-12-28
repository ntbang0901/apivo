//! A few quick questions about the repository holding a workspace.

use std::{path::Path, time::Duration};

use s1post_git::{Git, Limit};
use s1post_store::{MONITORS, Workspace};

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
        "s1post.yaml",
        s1post_scan::IGNORE_FILE,
        MONITORS,
    ];
    args.extend(Workspace::ITEM_PATHS);
    let out = Git::new(root).run(&args, limit).ok()?;
    u32::try_from(out.iter().filter(|byte| **byte == b'\n').count()).ok()
}

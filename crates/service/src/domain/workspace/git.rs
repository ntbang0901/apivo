//! Vài điều hỏi nhanh về repo chứa một workspace.

use std::{path::Path, time::Duration};

use s1post_git::{Git, Limit};

const PATIENCE: Duration = Duration::from_secs(5);

/// Số file của workspace chưa commit.
pub(super) fn changes(root: &Path) -> Option<u32> {
    Git::repo_of(root)?;
    let limit = Limit {
        timeout: PATIENCE,
        stop: None,
    };
    let args = [
        "status",
        "--porcelain",
        "--untracked-files=all",
        "--",
        "s1post.yaml",
        "collections",
        "environments",
        "globals.yaml",
    ];
    let out = Git::new(root).run(&args, limit).ok()?;
    u32::try_from(out.iter().filter(|byte| **byte == b'\n').count()).ok()
}

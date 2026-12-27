//! Hỏi Git xem một file được tạo và sửa lúc nào.

use std::{path::Path, time::Duration};

use s1post_git::{Git, SHORT};
use serde::Serialize;
use ts_rs::TS;

/// Repo rất lớn có thể phải tìm lâu; người dùng chỉ đang liếc qua nên không đợi.
const PATIENCE: Duration = Duration::from_secs(4);
/// Đếm số commit tới đây là đủ.
const MOST: usize = 10_000;

#[derive(Serialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
pub(crate) enum GitFacts {
    /// File không nằm trong repo nào.
    Outside,
    /// Máy chưa cài Git, Git trả lời quá lâu, hoặc không chịu đọc repo này.
    Unknown,
    /// Nằm trong repo nhưng chưa từng được commit.
    New,
    Tracked {
        created: Commit,
        changed: Commit,
        #[ts(type = "number")]
        commits: usize,
    },
}

#[derive(Clone, Serialize, TS)]
pub(crate) struct Commit {
    id: String,
    /// Mili giây từ 1970.
    #[ts(type = "number")]
    at: i64,
    author: String,
    title: String,
}

pub(super) fn read(path: &Path) -> GitFacts {
    let (Some(_), Some(dir)) = (Git::repo_of(path), path.parent()) else {
        return GitFacts::Outside;
    };
    let git = Git::new(dir).with_patience(PATIENCE);
    let Ok(log) = git.log(&[&path.to_string_lossy()], MOST, true) else {
        return GitFacts::Unknown;
    };
    let commits: Vec<Commit> = log.iter().map(commit).collect();
    match (commits.first(), commits.last()) {
        (Some(changed), Some(created)) => GitFacts::Tracked {
            created: created.clone(),
            changed: changed.clone(),
            commits: commits.len(),
        },
        _ => GitFacts::New,
    }
}

fn commit(found: &s1post_git::Commit) -> Commit {
    Commit {
        id: found.id.chars().take(SHORT).collect(),
        at: found.at,
        author: found.author.clone(),
        title: found.title.clone(),
    }
}

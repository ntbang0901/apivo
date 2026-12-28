//! Gọi lệnh `git` của người dùng, để cấu hình, khóa SSH và trình giữ mật khẩu của họ dùng được ngay.
//!
//! Cả app chỉ gọi git qua đây. Không lệnh nào được dừng lại hỏi, chạy hook hay chạy chương trình mà
//! cấu hình nằm trong repo chỉ tới.

mod error;
mod files;
mod history;
mod refs;
mod run;
mod status;
mod web;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

pub use error::{Error, Trouble, hide_passwords};
pub use history::{Commit, Touched};
pub use refs::{Branch, Remote, RemoteRefs, Tracked};
pub use run::{Limit, command};
pub use status::{FileStatus, Status};
pub use web::{gitlab_page, project_page, request_page, request_page_from, request_start};

/// Một thư mục đang làm việc với git. Đường dẫn đưa vào lệnh tính từ thư mục này.
#[derive(Clone, Debug)]
pub struct Git {
    dir: PathBuf,
    /// Thay cho cấu hình git của người dùng, dành cho test.
    config: Option<PathBuf>,
    /// Đợi lâu nhất chừng này với những lệnh chỉ làm trên máy.
    patience: Duration,
}

/// Lệnh đang chờ ghép hay rebase xong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfinished {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

impl Git {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            config: None,
            patience: run::LOCAL,
        }
    }

    #[must_use]
    pub fn with_config(mut self, config: Option<PathBuf>) -> Self {
        self.config = config;
        self
    }

    #[must_use]
    pub fn with_patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Thư mục gần nhất, kể cả chính nó, đang được git quản lý. Không chạy lệnh nào, vì gọi `git` trên
    /// máy Mac chưa cài công cụ dòng lệnh sẽ bật hộp thoại đòi cài.
    pub fn repo_of(dir: &Path) -> Option<PathBuf> {
        dir.ancestors()
            .find(|dir| dir.join(".git").exists())
            .map(Path::to_owned)
    }

    /// Nhánh đang đứng, đọc thẳng từ file để không phải chạy lệnh.
    pub fn branch_of(dir: &Path) -> Option<String> {
        let repo = Self::repo_of(dir)?;
        let head = std::fs::read_to_string(git_dir(&repo)?.join("HEAD")).ok()?;
        let head = head.trim();
        Some(match head.strip_prefix("ref: refs/heads/") {
            Some(branch) => branch.to_owned(),
            None => head.chars().take(SHORT).collect(),
        })
    }

    /// Đường dẫn từ gốc repo tới thư mục này, có dấu `/` ở cuối, hoặc trống khi nó là gốc.
    pub fn prefix(&self) -> Result<String, Error> {
        Ok(self
            .text(&["rev-parse", "--show-prefix"])?
            .trim_end()
            .to_owned())
    }

    pub fn unfinished(&self) -> Option<Unfinished> {
        let dir = git_dir(&Self::repo_of(&self.dir)?)?;
        let has = |name: &str| dir.join(name).exists();
        if has("rebase-merge") || has("rebase-apply") {
            Some(Unfinished::Rebase)
        } else if has("MERGE_HEAD") {
            Some(Unfinished::Merge)
        } else if has("CHERRY_PICK_HEAD") {
            Some(Unfinished::CherryPick)
        } else if has("REVERT_HEAD") {
            Some(Unfinished::Revert)
        } else {
            None
        }
    }

    /// Giá trị của một mục cấu hình, `None` khi chưa đặt.
    pub fn setting(&self, key: &str) -> Option<String> {
        let value = self.text(&["config", "--get", key]).ok()?;
        Some(value.trim_end().to_owned())
    }

    /// Đặt một mục cấu hình cho riêng repo này.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), Error> {
        self.text(&["config", key, value]).map(drop)
    }
}

/// Độ dài mã commit rút gọn.
pub const SHORT: usize = 7;

fn git_dir(repo: &Path) -> Option<PathBuf> {
    let git = repo.join(".git");
    if !git.is_file() {
        return Some(git);
    }
    // Worktree và submodule chỉ có một file trỏ sang chỗ thật.
    let text = std::fs::read_to_string(git).ok()?;
    Some(repo.join(text.strip_prefix("gitdir:")?.trim()))
}

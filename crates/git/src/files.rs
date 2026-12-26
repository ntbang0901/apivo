//! Những lệnh ghi nhận nhiều file một lúc. Đường dẫn đi qua đầu vào chứ không nằm trong dòng lệnh, vì
//! vài nghìn file là hệ điều hành không nhận nữa.

use std::time::Duration;

use crate::{Error, Git, Limit};

/// Ghi vài nghìn file lâu hơn đọc, và dừng giữa chừng thì tệ hơn đợi.
const PATIENCE: Duration = Duration::from_secs(120);
const FROM_INPUT: [&str; 2] = ["--pathspec-from-file=-", "--pathspec-file-nul"];

impl Git {
    /// Đưa các file vào index đúng như chúng đang có trên đĩa, kể cả việc đã bị xóa.
    pub fn stage(&self, paths: &[&str]) -> Result<(), Error> {
        self.feed(
            &["update-index", "--add", "--remove", "-z", "--stdin"],
            paths,
        )
    }

    /// Bỏ các file khỏi index mà không đụng tới bản trên đĩa. File không có ở đó thì thôi.
    pub fn unstage(&self, paths: &[&str]) -> Result<(), Error> {
        self.feed(&["update-index", "--force-remove", "-z", "--stdin"], paths)
    }

    /// Commit đúng những file này. File khác đã stage sẵn vẫn nằm yên ở đó.
    pub fn commit(&self, message: &str, paths: &[&str]) -> Result<(), Error> {
        let args = ["commit", "-q", "-m", message, FROM_INPUT[0], FROM_INPUT[1]];
        self.feed(&args, paths)
    }

    /// Đưa các file về đúng như ở commit cuối, cả trên đĩa lẫn trong index.
    pub fn restore(&self, paths: &[&str]) -> Result<(), Error> {
        let args = ["restore", "--source=HEAD", "--staged", "--worktree"];
        self.feed(&[&args[..], &FROM_INPUT].concat(), paths)
    }

    /// Danh sách trống thì không chạy, vì có lệnh sẽ hiểu là tất cả.
    fn feed(&self, args: &[&str], paths: &[&str]) -> Result<(), Error> {
        if paths.is_empty() {
            return Ok(());
        }
        let limit = Limit {
            timeout: PATIENCE,
            stop: None,
        };
        self.run_fed(args, paths.join("\0").into_bytes(), limit)
            .map(drop)
    }
}

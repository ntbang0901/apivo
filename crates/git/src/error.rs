//! Chuyện gì đã xảy ra, nói bằng lời người không quen dòng lệnh hiểu được.

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error(
        "máy này chưa có git. Hãy cài Git (trên macOS: chạy `xcode-select --install`) rồi thử lại"
    )]
    Missing,
    #[error("không chạy được git: {0}")]
    Start(String),
    #[error("quá {0} giây mà git chưa làm xong nên app đã dừng nó")]
    TimedOut(u64),
    #[error("đã dừng")]
    Cancelled,
    #[error("{}", .trouble.explain(.said))]
    Failed {
        code: i32,
        trouble: Trouble,
        /// Lời của git, đã bỏ mật khẩu.
        said: String,
    },
}

/// Loại lỗi hay gặp, để giao diện đưa ra đúng nút làm tiếp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Chưa đăng nhập được vào remote.
    Auth,
    /// Máy chưa từng nối tới server qua SSH.
    HostKey,
    /// Không nối được tới server.
    Network,
    /// Không có repo ở địa chỉ đó.
    NoRepo,
    /// Push bị từ chối vì remote có commit mà máy này chưa có.
    Behind,
    /// Có file đang sửa dở sẽ bị ghi đè.
    Dirty,
    /// Git chưa biết tên và email của người commit.
    Identity,
    /// Đang có chỗ xung đột chưa giải quyết.
    Conflict,
    /// Một lệnh git khác đang giữ kho.
    Locked,
    /// Chẳng còn gì để commit, thường vì nơi khác vừa commit xong.
    Nothing,
    /// Đợi quá lâu, thường vì mạng.
    Slow,
    /// Người dùng tự dừng.
    Stopped,
    Other,
}

impl Error {
    pub(crate) fn failed(code: i32, said: &str) -> Self {
        let said = hide_passwords(said);
        Self::Failed {
            code,
            trouble: Trouble::of(&said),
            said,
        }
    }

    pub fn trouble(&self) -> Trouble {
        match self {
            Self::Failed { trouble, .. } => *trouble,
            Self::TimedOut(_) => Trouble::Slow,
            Self::Cancelled => Trouble::Stopped,
            _ => Trouble::Other,
        }
    }
}

impl Trouble {
    fn of(said: &str) -> Self {
        let has = |words: &[&str]| words.iter().any(|word| said.contains(word));
        if has(&[
            "Author identity unknown",
            "unable to auto-detect email address",
            "empty ident name",
        ]) {
            Self::Identity
        } else if has(&[
            "could not read Username",
            "could not read Password",
            "Authentication failed",
            "returned error: 401",
            "returned error: 403",
            "Permission denied (",
            "terminal prompts disabled",
        ]) {
            Self::Auth
        } else if has(&["Host key verification failed"]) {
            Self::HostKey
        } else if has(&["index.lock", "another git process"]) {
            Self::Locked
        } else if has(&[
            "nothing to commit",
            "nothing added to commit",
            "no changes added to commit",
        ]) {
            Self::Nothing
        } else if has(&["non-fast-forward", "fetch first", "[rejected]"]) {
            Self::Behind
        } else if has(&[
            "would be overwritten",
            "cannot pull with rebase",
            "You have unstaged changes",
            "Please commit your changes or stash them",
        ]) {
            Self::Dirty
        } else if has(&[
            "CONFLICT",
            "unmerged files",
            "you have unmerged paths",
            "needs merge",
        ]) {
            Self::Conflict
        } else if has(&[
            "Repository not found",
            "does not appear to be a git repository",
            "' does not exist",
            "' not found",
        ]) {
            Self::NoRepo
        } else if has(&[
            "Could not resolve host",
            "unable to access",
            "Connection refused",
            "Connection timed out",
            "Operation timed out",
            "Network is unreachable",
            "No route to host",
            "Connection reset by",
            "Connection closed by",
        ]) {
            Self::Network
        } else {
            Self::Other
        }
    }

    fn explain(self, said: &str) -> String {
        let hint = match self {
            Self::Auth => {
                "Git không đăng nhập được vào remote. Hãy mở terminal và chạy lệnh git này một lần để đăng nhập, rồi thử lại"
            }
            Self::HostKey => {
                "máy này chưa từng nối tới server đó. Hãy mở terminal và nối một lần bằng `ssh` để xác nhận, rồi thử lại"
            }
            Self::Network => "không nối được tới server chứa repo. Kiểm tra mạng rồi thử lại",
            Self::NoRepo => {
                "không thấy repo ở địa chỉ này, hoặc tài khoản của bạn không được xem nó"
            }
            Self::Behind => "remote có commit mà máy này chưa có. Hãy pull trước rồi push lại",
            Self::Dirty => "có file đang sửa dở sẽ bị ghi đè. Hãy commit chúng trước rồi thử lại",
            Self::Identity => "Git chưa biết tên và email của bạn để ghi vào commit",
            Self::Conflict => "đang có chỗ xung đột chưa giải quyết",
            Self::Locked => {
                "một lệnh git khác đang chạy trong repo này. Đợi nó xong rồi thử lại. Chắc chắn không còn lệnh nào đang chạy thì xóa file index.lock trong thư mục .git"
            }
            Self::Nothing => {
                "không còn gì để commit, có thể nơi khác vừa commit những thay đổi này"
            }
            Self::Slow | Self::Stopped | Self::Other => "git không làm được việc này",
        };
        let reason = said
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with("fatal:") || line.starts_with("error:"))
            .or_else(|| said.lines().map(str::trim).find(|line| !line.is_empty()));
        match reason {
            // Những lỗi đã hiểu rõ thì lời của git chỉ làm rối.
            Some(reason) if matches!(self, Self::Other | Self::Network | Self::Auth) => {
                format!("{hint} ({reason})")
            }
            _ => hint.to_owned(),
        }
    }
}

/// Git in lại địa chỉ, mà địa chỉ có thể kèm `tên:mật khẩu@`.
pub fn hide_passwords(text: &str) -> String {
    let mut parts = text.split("://");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        out.push_str("://");
        let end = part
            .find(|c: char| c.is_whitespace() || matches!(c, '/' | '\'' | '"'))
            .unwrap_or(part.len());
        out.push_str(match part[..end].rfind('@') {
            Some(at) => &part[at + 1..],
            None => part,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_in_the_address_is_not_repeated() {
        let said = "fatal: unable to access 'https://an:mat%20khau@git.test/kho.git/': no";
        let text = Error::failed(128, said).to_string();
        assert!(!text.contains("khau"), "{text}");
        assert!(text.contains("https://git.test/kho.git/"), "{text}");
        assert_eq!(hide_passwords("git@git.test:kho"), "git@git.test:kho");
        assert_eq!(hide_passwords("https://đ@@é"), "https://é");
    }

    #[test]
    fn common_failures_are_recognised() {
        let of = |said| Error::failed(1, said).trouble();
        assert_eq!(
            of(" ! [rejected] main -> main (fetch first)"),
            Trouble::Behind
        );
        assert_eq!(
            of("*** Please tell me who you are.\nAuthor identity unknown"),
            Trouble::Identity
        );
        assert_eq!(
            of("error: Your local changes to the following files would be overwritten by merge"),
            Trouble::Dirty
        );
        assert_eq!(of("git@x: Permission denied (publickey)."), Trouble::Auth);
        assert_eq!(
            of("On branch main\nnothing to commit, working tree clean"),
            Trouble::Nothing
        );
        assert_eq!(
            of(
                "On branch main\nUntracked files:\n\tnothing added to commit but untracked files present"
            ),
            Trouble::Nothing
        );
        assert_eq!(
            of(
                "ssh: connect to host git.test port 22: Operation timed out\nfatal: Could not read from remote repository."
            ),
            Trouble::Network
        );
        // Server trả lời được mà không cho vào thì không phải lỗi mạng.
        assert_eq!(
            of("fatal: unable to access 'https://x/': The requested URL returned error: 403"),
            Trouble::Auth
        );
    }
}

//! What happened, said in words someone unfamiliar with the command line understands.

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error(
        "git is not installed on this machine. Install Git (on macOS, run `xcode-select --install`) and try again"
    )]
    Missing,
    #[error("could not run git: {0}")]
    Start(String),
    #[error("git did not finish within {0} seconds, so it was stopped")]
    TimedOut(u64),
    #[error("stopped")]
    Cancelled,
    #[error("{}", .trouble.explain(.said))]
    Failed {
        code: i32,
        trouble: Trouble,
        /// What git said, with passwords removed.
        said: String,
    },
}

/// Common kinds of failure, so the interface can offer the right next step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Could not sign in to the remote.
    Auth,
    /// This machine has never connected to the server over SSH.
    HostKey,
    /// The server is unreachable.
    Network,
    /// There is no repository at that address.
    NoRepo,
    /// The push was rejected because the remote has commits this machine does not.
    Behind,
    /// Uncommitted files would be overwritten.
    Dirty,
    /// Git does not know the committer's name and email.
    Identity,
    /// There are unresolved conflicts.
    Conflict,
    /// Another git command is holding the repository.
    Locked,
    /// Nothing left to commit, usually because something else just committed.
    Nothing,
    /// Waited too long, usually because of the network.
    Slow,
    /// The user stopped it.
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
                "Git could not sign in to the remote. Open a terminal, run this git command once to sign in, then try again"
            }
            Self::HostKey => {
                "this machine has never connected to that server. Open a terminal and connect once with `ssh` to confirm it, then try again"
            }
            Self::Network => {
                "could not reach the server that hosts the repository. Check your network and try again"
            }
            Self::NoRepo => {
                "no repository was found at this address, or your account cannot see it"
            }
            Self::Behind => {
                "the remote has commits this machine does not have. Pull first, then push again"
            }
            Self::Dirty => {
                "uncommitted files would be overwritten. Commit them first, then try again"
            }
            Self::Identity => "Git does not know your name and email to record in the commit",
            Self::Conflict => "there are unresolved conflicts",
            Self::Locked => {
                "another git command is running in this repository. Wait for it to finish and try again. If you are sure none is running, delete index.lock in the .git folder"
            }
            Self::Nothing => {
                "there is nothing left to commit; something else may have just committed these changes"
            }
            Self::Slow | Self::Stopped | Self::Other => "git could not do this",
        };
        let reason = said
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with("fatal:") || line.starts_with("error:"))
            .or_else(|| said.lines().map(str::trim).find(|line| !line.is_empty()));
        match reason {
            // For failures that are well understood, git's own words only confuse.
            Some(reason) if matches!(self, Self::Other | Self::Network | Self::Auth) => {
                format!("{hint} ({reason})")
            }
            _ => hint.to_owned(),
        }
    }
}

/// Git prints addresses back, and an address may carry `name:password@`.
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
        // A server that answers but refuses access is not a network error.
        assert_eq!(
            of("fatal: unable to access 'https://x/': The requested URL returned error: 403"),
            Trouble::Auth
        );
    }
}

//! Commands that record many files at once. Paths go through standard input instead of the command line,
//! because the operating system refuses a few thousand files.

use crate::{Error, Git, Limit};

const FROM_INPUT: [&str; 2] = ["--pathspec-from-file=-", "--pathspec-file-nul"];

impl Git {
    /// Stages the files exactly as they are on disk, deletions included.
    pub fn stage(&self, paths: &[&str]) -> Result<(), Error> {
        self.feed(
            &["update-index", "--add", "--remove", "-z", "--stdin"],
            paths,
        )
    }

    /// Removes the files from the index without touching them on disk. A file not there is ignored.
    pub fn unstage(&self, paths: &[&str]) -> Result<(), Error> {
        self.feed(&["update-index", "--force-remove", "-z", "--stdin"], paths)
    }

    /// Commits exactly these files. Other staged files stay as they are.
    pub fn commit(&self, message: &str, paths: &[&str]) -> Result<(), Error> {
        let args = ["commit", "-q", "-m", message, FROM_INPUT[0], FROM_INPUT[1]];
        self.feed(&args, paths)
    }

    /// Restores the files to the last commit, both on disk and in the index.
    pub fn restore(&self, paths: &[&str]) -> Result<(), Error> {
        let args = ["restore", "--source=HEAD", "--staged", "--worktree"];
        self.feed(&[&args[..], &FROM_INPUT].concat(), paths)
    }

    /// Does nothing for an empty list, because some commands would read it as everything.
    fn feed(&self, args: &[&str], paths: &[&str]) -> Result<(), Error> {
        if paths.is_empty() {
            return Ok(());
        }
        self.run_fed(args, paths.join("\0").into_bytes(), Limit::writing())
            .map(drop)
    }
}

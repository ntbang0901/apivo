//! Branches and remotes.

use std::time::Duration;

use crate::{Error, Git, Limit};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    /// A remote branch carries the remote name, such as `origin/main`.
    pub name: String,
    pub current: bool,
    pub remote: bool,
    pub upstream: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    pub name: String,
    /// With the password removed.
    pub url: String,
}

/// The branch of the same name on a remote that a local branch follows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tracked {
    pub remote: String,
    pub branch: String,
    /// The commit at the tip of that branch, as of the last fetch.
    pub head: String,
}

impl Tracked {
    /// As `git branch` shows it: `origin/main`.
    pub fn name(&self) -> String {
        format!("{}/{}", self.remote, self.branch)
    }
}

/// The branches of a repository that has not been cloned yet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RemoteRefs {
    pub default: Option<String>,
    pub branches: Vec<String>,
}

impl Git {
    pub fn branches(&self) -> Result<Vec<Branch>, Error> {
        let out = self.text(&[
            "for-each-ref",
            "--format=%(refname)%00%(HEAD)%00%(upstream:short)",
            "refs/heads",
            "refs/remotes",
        ])?;
        Ok(out.lines().filter_map(branch).collect())
    }

    pub fn remotes(&self) -> Result<Vec<Remote>, Error> {
        let out = self.text(&["remote", "-v"])?;
        Ok(out.lines().filter_map(remote).collect())
    }

    /// The commit at the tip of a local branch.
    pub fn head_of(&self, branch: &str) -> Result<String, Error> {
        let full = format!("refs/heads/{branch}^{{commit}}");
        let out = self.text(&["rev-parse", "--verify", "--quiet", &full])?;
        Ok(out.trim().to_owned())
    }

    /// `None` when the branch follows nothing, or follows a differently named one such as `main`:
    /// deleting that on the remote would delete what other people use.
    pub fn tracked(&self, branch: &str) -> Option<Tracked> {
        let remote = self.setting(&format!("branch.{branch}.remote"))?;
        let merge = self.setting(&format!("branch.{branch}.merge"))?;
        if remote == "." || merge != format!("refs/heads/{branch}") {
            return None;
        }
        let full = format!("refs/remotes/{remote}/{branch}");
        let head = self
            .text(&["rev-parse", "--verify", "--quiet", &full])
            .ok()?;
        Some(Tracked {
            remote,
            branch: branch.to_owned(),
            head: head.trim().to_owned(),
        })
    }

    /// The branch is open in some working folder, so git will not delete it.
    pub fn is_checked_out(&self, branch: &str) -> Result<bool, Error> {
        let full = format!("refs/heads/{branch}");
        let out = self.text(&["for-each-ref", "--format=%(worktreepath)", &full])?;
        Ok(!out.trim().is_empty())
    }

    /// Whether some branch or tag still holds `commit` after deleting this branch and the `leaving` one
    /// on the remote. Stashes and other refs do not count, as they get dropped without notice.
    pub fn is_held(
        &self,
        branch: &str,
        commit: &str,
        leaving: Option<&Tracked>,
    ) -> Result<bool, Error> {
        let holders = self.text(&[
            "for-each-ref",
            "--contains",
            commit,
            "--format=%(refname)",
            "refs/heads",
            "refs/remotes",
            "refs/tags",
        ])?;
        let own = format!("refs/heads/{branch}");
        let remote = leaving.map(|one| format!("refs/remotes/{}", one.name()));
        Ok(holders
            .lines()
            .any(|one| one != own && Some(one) != remote.as_deref()))
    }

    /// Deletes the local branch even when it is not merged. The caller asks the user first.
    pub fn delete_branch(&self, branch: &str) -> Result<(), Error> {
        self.run(&["branch", "-D", "--", branch], Limit::writing())?;
        Ok(())
    }

    /// Deletes the branch on the remote, unless the remote has commits this machine has not seen.
    pub fn delete_remote_branch(&self, tracked: &Tracked, limit: Limit<'_>) -> Result<(), Error> {
        let full = format!("refs/heads/{}", tracked.branch);
        let lease = format!("--force-with-lease={full}:{}", tracked.head);
        let gone = format!(":{full}");
        self.run(&["push", &lease, "--", &tracked.remote, &gone], limit)?;
        Ok(())
    }

    /// Creates a deleted branch again, `head` being its old commit.
    pub fn restore_branch(&self, branch: &str, head: &str) -> Result<(), Error> {
        self.run(&["branch", "--", branch, head], Limit::writing())?;
        Ok(())
    }

    /// Pushes a deleted remote branch back at the `commit` it was on. A branch that now exists there is
    /// not overwritten.
    pub fn push_back(
        &self,
        remote: &str,
        branch: &str,
        commit: &str,
        limit: Limit<'_>,
    ) -> Result<(), Error> {
        let full = format!("refs/heads/{branch}");
        let both = format!("{commit}:{full}");
        let lease = format!("--force-with-lease={full}:");
        self.run(&["push", &lease, "--", remote, &both], limit)?;
        Ok(())
    }

    pub fn follow(&self, branch: &str, upstream: &str) -> Result<(), Error> {
        let to = format!("--set-upstream-to={upstream}");
        self.run(&["branch", &to, "--", branch], Limit::writing())?;
        Ok(())
    }

    /// Asks the repository at `url` which branches it has.
    pub fn remote_refs(&self, url: &str, limit: Limit<'_>) -> Result<RemoteRefs, Error> {
        let limit = Limit {
            timeout: limit.timeout.min(Duration::from_secs(60)),
            ..limit
        };
        let out = self.run(&["ls-remote", "--symref", "--", url], limit)?;
        Ok(refs(&String::from_utf8_lossy(&out)))
    }
}

fn branch(line: &str) -> Option<Branch> {
    let mut fields = line.split('\0');
    let full = fields.next()?;
    let current = fields.next()? == "*";
    let upstream = fields.next().filter(|name| !name.is_empty());
    let (name, remote) = match full.strip_prefix("refs/heads/") {
        Some(name) => (name, false),
        None => (full.strip_prefix("refs/remotes/")?, true),
    };
    if remote && name.ends_with("/HEAD") {
        return None;
    }
    Some(Branch {
        name: name.to_owned(),
        current,
        remote,
        upstream: upstream.map(str::to_owned),
    })
}

fn remote(line: &str) -> Option<Remote> {
    let (name, rest) = line.split_once('\t')?;
    let url = rest.strip_suffix(" (fetch)")?;
    Some(Remote {
        name: name.to_owned(),
        url: crate::hide_passwords(url),
    })
}

fn refs(out: &str) -> RemoteRefs {
    let mut found = RemoteRefs::default();
    for line in out.lines() {
        if let Some(target) = line.strip_prefix("ref: refs/heads/") {
            if let Some((name, "HEAD")) = target.split_once('\t') {
                found.default = Some(name.to_owned());
            }
        } else if let Some((_, name)) = line.split_once("\trefs/heads/") {
            found.branches.push(name.to_owned());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_branches_and_the_default_one() {
        let out = "ref: refs/heads/main\tHEAD\nabc\tHEAD\nabc\trefs/heads/dev\nabc\trefs/heads/feature/x\nabc\trefs/tags/v1\n";
        let found = refs(out);
        assert_eq!(found.default.as_deref(), Some("main"));
        assert_eq!(found.branches, ["dev", "feature/x"]);
    }
}

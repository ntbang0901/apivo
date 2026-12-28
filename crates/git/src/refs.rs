//! Nhánh và remote.

use std::time::Duration;

use crate::{Error, Git, Limit};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    /// Nhánh ở remote mang cả tên remote, như `origin/main`.
    pub name: String,
    pub current: bool,
    pub remote: bool,
    pub upstream: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    pub name: String,
    /// Đã bỏ mật khẩu.
    pub url: String,
}

/// Nhánh cùng tên trên remote mà nhánh ở máy đang theo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tracked {
    pub remote: String,
    pub branch: String,
    /// Commit ở đầu nhánh đó, theo lần lấy về gần nhất.
    pub head: String,
}

impl Tracked {
    /// Như `git branch` hiện: `origin/main`.
    pub fn name(&self) -> String {
        format!("{}/{}", self.remote, self.branch)
    }
}

/// Những nhánh có ở một repo chưa chép về.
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

    /// Commit ở đầu một nhánh trên máy.
    pub fn head_of(&self, branch: &str) -> Result<String, Error> {
        let full = format!("refs/heads/{branch}^{{commit}}");
        let out = self.text(&["rev-parse", "--verify", "--quiet", &full])?;
        Ok(out.trim().to_owned())
    }

    /// `None` khi nhánh không theo nhánh nào, hoặc theo một nhánh tên khác như `main`: xóa nhánh đó
    /// trên remote là xóa thứ người khác đang dùng.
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

    /// Nhánh đang được mở ở một thư mục làm việc nào đó, nên git không cho xóa.
    pub fn is_checked_out(&self, branch: &str) -> Result<bool, Error> {
        let full = format!("refs/heads/{branch}");
        let out = self.text(&["for-each-ref", "--format=%(worktreepath)", &full])?;
        Ok(!out.trim().is_empty())
    }

    /// Xóa nhánh này, và cả nhánh `leaving` trên remote, thì `commit` còn nhánh hay tag nào giữ
    /// không. Stash và những ref khác không tính, vì chúng bị bỏ lúc nào không hay.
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

    /// Xóa nhánh trên máy, kể cả khi nó chưa được gộp. Nơi gọi hỏi người dùng trước.
    pub fn delete_branch(&self, branch: &str) -> Result<(), Error> {
        self.run(&["branch", "-D", "--", branch], Limit::writing())?;
        Ok(())
    }

    /// Xóa nhánh trên remote. Không xóa khi remote đã có commit mà máy này chưa thấy.
    pub fn delete_remote_branch(&self, tracked: &Tracked, limit: Limit<'_>) -> Result<(), Error> {
        let full = format!("refs/heads/{}", tracked.branch);
        let lease = format!("--force-with-lease={full}:{}", tracked.head);
        let gone = format!(":{full}");
        self.run(&["push", &lease, "--", &tracked.remote, &gone], limit)?;
        Ok(())
    }

    /// Tạo lại một nhánh đã xóa, `head` là commit cũ của nó.
    pub fn restore_branch(&self, branch: &str, head: &str) -> Result<(), Error> {
        self.run(&["branch", "--", branch, head], Limit::writing())?;
        Ok(())
    }

    /// Đẩy lại một nhánh đã xóa trên remote, ở đúng `commit` nó đang đứng lúc bị xóa. Remote đã có
    /// nhánh đó thì không ghi đè.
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

    /// Hỏi repo ở `url` có những nhánh nào.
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

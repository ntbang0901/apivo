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

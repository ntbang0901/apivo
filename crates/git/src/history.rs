//! Commits and file contents at each commit.

use crate::{Error, Git};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    /// Milliseconds since 1970.
    pub at: i64,
    pub author: String,
    pub title: String,
    /// The files this commit changed against its first parent. Empty for a merge commit.
    pub files: Vec<Touched>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Touched {
    /// `A` added, `M` modified, `D` deleted, `R` renamed.
    pub status: char,
    /// Relative to the repository root.
    pub path: String,
    /// The name before renaming.
    pub from: Option<String>,
}

const FORMAT: &str = "--format=%x01%H%x00%at%x00%an%x00%s%x00";

impl Git {
    /// Commits touching these paths, newest first. `follow` also follows old names, and only works with
    /// exactly one file.
    pub fn log(&self, paths: &[&str], limit: usize, follow: bool) -> Result<Vec<Commit>, Error> {
        let limit = format!("-n{limit}");
        let mut args = vec![
            "log",
            "--no-ext-diff",
            "--no-textconv",
            "--name-status",
            "-z",
            "-M",
            FORMAT,
            &limit,
        ];
        if follow {
            args.push("--follow");
        }
        args.push("--");
        args.extend(paths);
        match self.run(&args, self.local()) {
            Ok(out) => Ok(parse(&String::from_utf8_lossy(&out))),
            // In a brand new repository `git log` fails.
            Err(_) if self.is_unborn() => Ok(vec![]),
            Err(error) => Err(error),
        }
    }

    /// Every content ever committed for the files in this folder: the content id and the path relative
    /// to the folder. Each content once.
    pub fn every_version(&self) -> Result<Vec<(String, String)>, Error> {
        let args = [
            "log",
            "--all",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--raw",
            "--no-abbrev",
            "--relative",
            "--format=",
            "-z",
            "--",
            ".",
        ];
        let out = match self.run(&args, self.local()) {
            Ok(out) => out,
            Err(_) if self.is_unborn() => return Ok(vec![]),
            Err(error) => return Err(error),
        };
        let out = String::from_utf8_lossy(&out);
        let mut fields = out.split('\0');
        let mut seen = std::collections::HashSet::new();
        let mut found = vec![];
        while let (Some(change), Some(path)) = (fields.next(), fields.next()) {
            // `:old mode, new mode, old id, new id, status`. A deleted file has a new id of all zeros.
            let Some(id) = change.split(' ').nth(3) else {
                continue;
            };
            if id.bytes().any(|byte| byte != b'0') && seen.insert(id.to_owned()) {
                found.push((id.to_owned(), path.to_owned()));
            }
        }
        Ok(found)
    }

    /// The repository has no commit yet.
    pub fn is_unborn(&self) -> bool {
        self.text(&["for-each-ref", "--count=1"])
            .is_ok_and(|refs| refs.is_empty())
    }

    /// The content of each `<commit>:<path from the repository root>`, `None` when there is no such file.
    pub fn blobs(&self, specs: &[String]) -> Result<Vec<Option<Vec<u8>>>, Error> {
        if specs.is_empty() {
            return Ok(vec![]);
        }
        let input: String = specs
            .iter()
            .map(|spec| format!("{}\n", spec.replace('\n', " ")))
            .collect();
        let out = self.run_fed(&["cat-file", "--batch"], input.into_bytes(), self.local())?;
        let mut rest = out.as_slice();
        let mut found = vec![];
        for _ in specs {
            let Some(end) = rest.iter().position(|byte| *byte == b'\n') else {
                found.push(None);
                continue;
            };
            let header = String::from_utf8_lossy(&rest[..end]).into_owned();
            rest = &rest[end + 1..];
            let mut words = header.rsplit(' ');
            let size = words.next().and_then(|size| size.parse::<usize>().ok());
            let is_file = words.next() == Some("blob");
            let Some(size) = size else {
                found.push(None);
                continue;
            };
            let content = rest.get(..size).map(<[u8]>::to_vec);
            found.push(content.filter(|_| is_file));
            rest = rest.get(size + 1..).unwrap_or_default();
        }
        Ok(found)
    }
}

fn parse(out: &str) -> Vec<Commit> {
    out.split('\u{1}')
        .skip(1)
        .filter_map(|record| {
            let mut fields = record.split('\0');
            let id = fields.next()?.to_owned();
            let at = fields.next()?.parse::<i64>().ok()? * 1000;
            let author = fields.next()?.to_owned();
            let title = fields.next()?.to_owned();
            let mut files = vec![];
            while let Some(status) = fields.next() {
                let status = status.trim_start_matches('\n');
                let Some(status) = status.chars().next() else {
                    continue;
                };
                let first = fields.next()?.to_owned();
                let (path, from) = match status {
                    'R' | 'C' => (fields.next()?.to_owned(), Some(first)),
                    _ => (first, None),
                };
                files.push(Touched { status, path, from });
            }
            Some(Commit {
                id,
                at,
                author,
                title,
                files,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commits_and_their_files_are_read() {
        let out = "\u{1}aaa\x001700000000\0An\0Đổi tên\0\0\nR087\0cu.yaml\0mới.yaml\0M\0b.yaml\0\
            \u{1}bbb\x001600000000\0Bình\0Ghép nhánh\0";
        let commits = parse(out);
        assert_eq!(commits.len(), 2);
        assert_eq!(
            (commits[0].at, &*commits[0].title),
            (1_700_000_000_000, "Đổi tên")
        );
        assert_eq!(commits[0].files[0].from.as_deref(), Some("cu.yaml"));
        assert_eq!(commits[0].files[0].path, "mới.yaml");
        assert_eq!(commits[0].files[1].status, 'M');
        assert!(commits[1].files.is_empty());
    }
}

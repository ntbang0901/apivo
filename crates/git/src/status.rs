//! Reads `git status --porcelain=v2 -z`.

use crate::{Error, Git};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// `None` when on a commit rather than a branch.
    pub branch: Option<String>,
    /// `None` when the repository has no commit yet.
    pub head: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub files: Vec<FileStatus>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStatus {
    /// Relative to the root, with `/`.
    pub path: String,
    /// The old name, when git knows the file was renamed.
    pub from: Option<String>,
    /// State in the index; `.` is unchanged, `?` is a new file.
    pub index: char,
    /// State in the working folder.
    pub tree: char,
    pub conflict: bool,
}

impl Git {
    /// Every file differing from the last commit, including outside the working folder.
    pub fn status(&self) -> Result<Status, Error> {
        let out = self.run(
            &[
                "status",
                "--porcelain=v2",
                "-z",
                "--branch",
                "--untracked-files=all",
            ],
            self.local(),
        )?;
        Ok(parse(&String::from_utf8_lossy(&out)))
    }
}

fn parse(out: &str) -> Status {
    let mut status = Status::default();
    let mut records = out.split('\0');
    while let Some(record) = records.next() {
        if let Some(header) = record.strip_prefix("# branch.") {
            let (key, value) = header.split_once(' ').unwrap_or((header, ""));
            match key {
                "oid" if value != "(initial)" => status.head = Some(value.to_owned()),
                "head" if value != "(detached)" => status.branch = Some(value.to_owned()),
                "upstream" => status.upstream = Some(value.to_owned()),
                "ab" => {
                    let mut counts = value.split(' ').map(|one| one.get(1..)?.parse().ok());
                    status.ahead = counts.next().flatten().unwrap_or(0);
                    status.behind = counts.next().flatten().unwrap_or(0);
                }
                _ => {}
            }
            continue;
        }
        // The number of fields before the path differs by line type.
        let (fields, conflict) = match record.chars().next() {
            Some('1') => (8, false),
            Some('2') => (9, false),
            Some('u') => (10, true),
            Some('?') => (1, false),
            _ => continue,
        };
        let mut parts = record.splitn(fields + 1, ' ');
        let kind = parts.next().unwrap_or_default();
        let codes = if kind == "?" {
            "??"
        } else {
            parts.next().unwrap_or_default()
        };
        let Some(path) = record.splitn(fields + 1, ' ').last() else {
            continue;
        };
        let mut codes = codes.chars();
        status.files.push(FileStatus {
            path: path.to_owned(),
            from: (kind == "2").then(|| records.next().unwrap_or_default().to_owned()),
            index: codes.next().unwrap_or('.'),
            tree: codes.next().unwrap_or('.'),
            conflict,
        });
    }
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_line_is_read() {
        let out = "# branch.oid abc\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -1\0\
            1 .M N... 100644 100644 100644 h h thư mục/a b.yaml\0\
            2 R. N... 100644 100644 100644 h h R100 moi.yaml\0cu.yaml\0\
            u UU N... 100644 100644 100644 100644 h h h xung dot.yaml\0\
            ? la.txt\0";
        let status = parse(out);
        assert_eq!(
            (status.branch.as_deref(), status.ahead, status.behind),
            (Some("main"), 2, 1)
        );
        let paths: Vec<_> = status
            .files
            .iter()
            .map(|file| (&*file.path, file.index, file.tree))
            .collect();
        assert_eq!(
            paths,
            [
                ("thư mục/a b.yaml", '.', 'M'),
                ("moi.yaml", 'R', '.'),
                ("xung dot.yaml", 'U', 'U'),
                ("la.txt", '?', '?')
            ]
        );
        assert_eq!(status.files[1].from.as_deref(), Some("cu.yaml"));
        assert!(status.files[2].conflict);
    }

    #[test]
    fn a_repository_without_commits_has_no_head() {
        let status = parse("# branch.oid (initial)\0# branch.head main\0");
        assert_eq!(status.head, None);
        assert_eq!(status.branch.as_deref(), Some("main"));
    }
}

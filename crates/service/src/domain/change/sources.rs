//! Đọc các bản cũ từ hai nguồn: cơ sở dữ liệu trên máy và Git.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::PathBuf,
};

use s1post_git::{Commit, Git};
use s1post_local::{ChangeKind, ChangeRow};
use s1post_store::{Doc, Kind, Parsed, diff, kind_of, parse_file};

use super::{HistoryAction, MOST, VersionItem, VersionView};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::git::{group_file, homes},
};

/// Số commit đọc nhiều nhất cho một danh sách.
const COMMITS: usize = 100;

/// Một mốc trong lịch sử.
pub(super) enum Point {
    Local(i64),
    Git(String),
}

impl Point {
    pub fn parse(reference: &str) -> Result<Self, ApiError> {
        let wrong = || ApiError::invalid("mốc lịch sử không đúng");
        match reference.split_once(':').ok_or_else(wrong)? {
            ("local", id) => id.parse().map(Self::Local).map_err(|_| wrong()),
            ("git", id) if !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit()) => {
                Ok(Self::Git(id.to_owned()))
            }
            _ => Err(wrong()),
        }
    }
}

/// Một phần tử như nó ở một mốc.
#[derive(Clone)]
pub(super) struct Node {
    pub parsed: Parsed,
    pub parent: Option<String>,
    pub kind: Kind,
}

/// Một phần tử ngay trước và ngay sau một thay đổi.
pub(super) struct Version {
    pub before: Option<Parsed>,
    pub after: Option<Parsed>,
    /// Nơi chứa nó ở bản đó.
    pub parent: Option<String>,
}

impl Version {
    /// Nội dung sẽ được đưa về: bản sau thay đổi, còn lần xóa thì là bản cuối cùng trước khi xóa.
    pub fn kept(&self) -> Option<&Parsed> {
        self.after.as_ref().or(self.before.as_ref())
    }
}

/// Phần tử đang có, chụp lại để làm việc ở ngoài khóa của workspace.
pub(super) struct Now {
    pub written: Doc,
    pub name: String,
    pub parent: Option<String>,
    pub kind: Kind,
    pub order: i64,
    /// Tính từ thư mục workspace.
    pub path: String,
}

struct Repo {
    git: Git,
    prefix: String,
}

impl Repo {
    /// Commit của mọi thứ trong một collection hay folder mà `file` mô tả. Đổi tên nó là đổi tên
    /// thư mục, nên phải hỏi cả những thư mục cũ, không thì mọi thứ bên trong trông như mới tạo.
    fn group_log(&self, file: &str) -> Result<Vec<Commit>, s1post_git::Error> {
        fn dir(path: &str) -> &str {
            path.rsplit_once('/').map_or("", |(dir, _)| dir)
        }
        let renames = self.git.log(&[file], COMMITS, true)?;
        let former = renames
            .iter()
            .flat_map(|commit| &commit.files)
            .filter_map(|touched| touched.from.as_deref()?.strip_prefix(&self.prefix));
        let dirs: BTreeSet<&str> = former.chain([file]).map(dir).collect();
        let dirs: Vec<&str> = dirs.into_iter().collect();
        self.git.log(&dirs, COMMITS, false)
    }

    /// ID của collection hay folder chứa file này lúc có commit, hoặc ngay trước đó khi chính commit
    /// này xóa cả nơi chứa.
    fn parent_of(&self, sha: &str, path: &str) -> Result<Option<String>, s1post_git::Error> {
        let Some(home) = homes(path).pop() else {
            return Ok(None);
        };
        let file = group_file(&home);
        let specs = ["", "^"].map(|at| format!("{sha}{at}:{}{file}", self.prefix));
        let found = self.git.blobs(&specs)?.into_iter().flatten();
        let mut parsed = found.filter_map(|bytes| parse(&file, &bytes));
        Ok(parsed.next().map(|parsed| item_of(&file, &parsed)))
    }
}

pub(super) struct History<'a> {
    ctx: &'a Ctx,
    pub now: HashMap<String, Now>,
    repo: Option<Repo>,
}

fn parse(path: &str, bytes: &[u8]) -> Option<Parsed> {
    let kind = kind_of(path)?;
    parse_file(kind, bytes).ok()
}

fn item_of(path: &str, parsed: &Parsed) -> String {
    if path == "globals.yaml" {
        return s1post_store::GLOBALS.to_owned();
    }
    let written = parsed.id.clone();
    written.unwrap_or_else(|| s1post_store::id_from(path))
}

/// Loại suy ra từ chữ đã lưu trong cơ sở dữ liệu.
fn kind_named(name: &str) -> Option<Kind> {
    serde_json::from_value(name.into()).ok()
}

impl<'a> History<'a> {
    pub fn read(ctx: &'a Ctx) -> Result<Self, ApiError> {
        let space = ctx.space()?;
        let root: PathBuf = space.root.clone();
        let now = space.edit(&ctx.app, |files| {
            let entries = files.entries().filter(|entry| entry.problem.is_none());
            Ok(entries
                .map(|entry| {
                    let path = entry.path.strip_prefix(&root).unwrap_or(&entry.path);
                    let one = Now {
                        written: entry.written().as_ref().clone(),
                        name: entry.doc.name().to_owned(),
                        parent: entry.parent.clone(),
                        kind: entry.kind,
                        order: entry.order,
                        path: path.to_string_lossy().replace('\\', "/"),
                    };
                    (entry.id.clone(), one)
                })
                .collect())
        })?;
        let repo = Git::repo_of(&root).and_then(|_| {
            let git = Git::new(&root).with_config(ctx.app.git_config());
            // Không hỏi được Git thì vẫn còn lịch sử trên máy.
            let prefix = git.prefix().ok()?;
            Some(Repo { git, prefix })
        });
        Ok(Self { ctx, now, repo })
    }

    pub fn current(&self, item: &str) -> Option<Doc> {
        self.now.get(item).map(|now| now.written.clone())
    }

    fn rows(&self) -> Result<Vec<ChangeRow>, ApiError> {
        Ok(self.ctx.db().changes(&self.ctx.space()?.id)?)
    }

    fn stored(&self, row: &ChangeRow) -> Result<Option<Parsed>, ApiError> {
        let text = self.ctx.db().change_text(&self.ctx.space()?.id, row.id)?;
        let kind = kind_named(&row.kind);
        Ok(text
            .zip(kind)
            .and_then(|(text, kind)| parse_file(kind, text.as_bytes()).ok()))
    }

    fn is_group(&self, item: &str) -> bool {
        let kind = self.now.get(item).map(|now| now.kind);
        matches!(kind, Some(Kind::Collection | Kind::Folder))
    }

    /// Phần tử cùng mọi thứ từng nằm bên trong nó.
    fn members(&self, id: &str, rows: &[ChangeRow]) -> HashSet<String> {
        let mut members = HashSet::from([id.to_owned()]);
        loop {
            let before = members.len();
            let now = self.now.iter().map(|(id, now)| (id, &now.parent));
            let then = rows.iter().map(|row| (&row.item, &row.parent));
            for (item, parent) in now.chain(then) {
                if parent
                    .as_ref()
                    .is_some_and(|parent| members.contains(parent))
                {
                    members.insert(item.clone());
                }
            }
            if members.len() == before {
                return members;
            }
        }
    }

    /// Các bản app tự giữ, của một phần tử hoặc của cả workspace.
    pub fn local(&self, id: Option<&str>) -> Result<Vec<VersionView>, ApiError> {
        let rows = self.rows()?;
        let group = id.is_some_and(|id| self.is_group(id));
        let members = id.map(|id| match group {
            true => self.members(id, &rows),
            false => HashSet::from([id.to_owned()]),
        });
        // Bản đầu chỉ đáng hiện ở lịch sử của chính phần tử đó, để đưa về được.
        let with_baseline = id.is_some() && !group;
        let mut previous: HashMap<&str, &ChangeRow> = HashMap::new();
        let mut picked = vec![];
        for row in &rows {
            let before = previous.insert(&row.item, row);
            let is_member = members
                .as_ref()
                .is_none_or(|members| members.contains(&row.item));
            if is_member && (with_baseline || row.action != ChangeKind::Baseline) {
                picked.push((row, before));
            }
        }
        picked
            .into_iter()
            .rev()
            .take(MOST)
            .map(|(row, before)| {
                let parts = match (before, row.action) {
                    (Some(before), action) if action != ChangeKind::Removed => {
                        match (self.stored(before)?, self.stored(row)?) {
                            (Some(old), Some(new)) => diff(&old.doc, &new.doc),
                            _ => vec![],
                        }
                    }
                    _ => vec![],
                };
                Ok(VersionView {
                    reference: format!("local:{}", row.id),
                    at: row.at,
                    author: None,
                    title: None,
                    items: vec![VersionItem {
                        item: row.item.clone(),
                        name: row.name.clone(),
                        kind: kind_named(&row.kind),
                        action: row.action.into(),
                        parts,
                    }],
                })
            })
            .collect()
    }

    /// Các commit đụng tới một phần tử, hoặc tới cả workspace.
    pub fn git(&self, id: Option<&str>) -> Result<Vec<VersionView>, ApiError> {
        let Some(repo) = &self.repo else {
            return Ok(vec![]);
        };
        let found = match id {
            None => repo.git.log(
                &["s1post.yaml", "collections", "environments", "globals.yaml"],
                COMMITS,
                false,
            ),
            Some(id) => {
                let Some(now) = self.now.get(id) else {
                    return Ok(vec![]);
                };
                match now.kind {
                    Kind::Collection | Kind::Folder => repo.group_log(&now.path),
                    Kind::Request | Kind::Environment => repo.git.log(&[&now.path], COMMITS, true),
                }
            }
        };
        // Repo hỏng hay git quá chậm thì vẫn còn lịch sử trên máy.
        let Ok(commits) = found else {
            return Ok(vec![]);
        };
        let mut specs = vec![];
        for commit in &commits {
            for file in &commit.files {
                specs.push(format!("{}:{}", commit.id, file.path));
                specs.push(format!(
                    "{}^:{}",
                    commit.id,
                    file.from.as_ref().unwrap_or(&file.path)
                ));
            }
        }
        let mut blobs = repo.git.blobs(&specs)?.into_iter();
        let mut versions = vec![];
        for commit in commits {
            let mut items = vec![];
            for file in &commit.files {
                let (new, old) = (blobs.next().flatten(), blobs.next().flatten());
                let Some(path) = file.path.strip_prefix(&repo.prefix) else {
                    continue;
                };
                let new = new.and_then(|bytes| parse(path, &bytes));
                let old = old.and_then(|bytes| parse(path, &bytes));
                let Some(shown) = new.as_ref().or(old.as_ref()) else {
                    continue;
                };
                let action = match file.status {
                    'A' => HistoryAction::Created,
                    'D' => HistoryAction::Removed,
                    'R' => HistoryAction::Moved,
                    _ => HistoryAction::Edited,
                };
                items.push(VersionItem {
                    item: item_of(path, shown),
                    name: shown.doc.name().to_owned(),
                    kind: kind_of(path),
                    action,
                    parts: match (&old, &new) {
                        (Some(old), Some(new)) => diff(&old.doc, &new.doc),
                        _ => vec![],
                    },
                });
            }
            if !items.is_empty() {
                versions.push(VersionView {
                    reference: format!("git:{}", commit.id),
                    at: commit.at,
                    author: Some(commit.author),
                    title: Some(commit.title),
                    items,
                });
            }
        }
        Ok(versions)
    }

    pub fn version(&self, item: &str, point: &Point) -> Result<Version, ApiError> {
        let gone = || ApiError::not_found("bản này không còn trong lịch sử");
        match point {
            Point::Local(id) => {
                let rows = self.rows()?;
                let mine: Vec<&ChangeRow> = rows.iter().filter(|row| row.item == item).collect();
                let at = mine.iter().position(|row| row.id == *id).ok_or_else(gone)?;
                let row = mine[at];
                let before = at
                    .checked_sub(1)
                    .map(|at| self.stored(mine[at]))
                    .transpose()?;
                let kept = self.stored(row)?;
                let removed = row.action == ChangeKind::Removed;
                Ok(Version {
                    before: match removed {
                        true => kept.clone(),
                        false => before.flatten(),
                    },
                    after: kept.filter(|_| !removed),
                    parent: row.parent.clone(),
                })
            }
            Point::Git(sha) => {
                let repo = self.repo.as_ref().ok_or_else(gone)?;
                let names = repo.git.run(
                    &[
                        "diff-tree",
                        "-r",
                        "-z",
                        "-M",
                        "--root",
                        "--name-status",
                        "--no-commit-id",
                        sha,
                    ],
                    s1post_git::Limit::default(),
                )?;
                let names = String::from_utf8_lossy(&names);
                let mut fields = names.split('\0').filter(|field| !field.is_empty());
                let mut files = vec![];
                while let (Some(status), Some(first)) = (fields.next(), fields.next()) {
                    let second = status.starts_with('R').then(|| fields.next()).flatten();
                    files.push((first.to_owned(), second.unwrap_or(first).to_owned()));
                }
                for (old, new) in files {
                    let Some(path) = new.strip_prefix(&repo.prefix) else {
                        continue;
                    };
                    let mut blobs = repo
                        .git
                        .blobs(&[format!("{sha}:{new}"), format!("{sha}^:{old}")])?
                        .into_iter();
                    let after = blobs.next().flatten().and_then(|bytes| parse(path, &bytes));
                    let before = blobs.next().flatten().and_then(|bytes| parse(path, &bytes));
                    let shown = after.as_ref().or(before.as_ref());
                    if shown.is_some_and(|parsed| item_of(path, parsed) == item) {
                        let parent = match self.now.get(item) {
                            Some(now) => now.parent.clone(),
                            None => repo.parent_of(sha, path)?,
                        };
                        return Ok(Version {
                            before,
                            after,
                            parent,
                        });
                    }
                }
                Err(gone())
            }
        }
    }

    /// Cả workspace như nó ở mốc này.
    pub fn snapshot(&self, point: &Point) -> Result<HashMap<String, Node>, ApiError> {
        match point {
            Point::Local(id) => self.local_snapshot(*id),
            Point::Git(sha) => self.git_snapshot(sha),
        }
    }

    fn local_snapshot(&self, point: i64) -> Result<HashMap<String, Node>, ApiError> {
        let rows = self.rows()?;
        let mut by_item: HashMap<&str, Vec<&ChangeRow>> = HashMap::new();
        for row in &rows {
            by_item.entry(&row.item).or_default().push(row);
        }
        let mut found = HashMap::new();
        for (item, rows) in &by_item {
            let last = rows.iter().rev().find(|row| row.id <= point);
            // Bản lúc đó không có, hoặc đã quá hạn giữ: bản cũ nhất còn lại là gần đúng nhất. Chỉ
            // thứ được tạo sau mốc đó mới là lúc đó chưa có.
            let is_later = |row: &&&ChangeRow| {
                matches!(row.action, ChangeKind::Created | ChangeKind::Imported)
            };
            let row = match last {
                Some(row) if row.action == ChangeKind::Removed => continue,
                Some(row) => row,
                None => match rows.first().filter(|row| !is_later(row)) {
                    Some(row) => row,
                    None => continue,
                },
            };
            if let (Some(parsed), Some(kind)) = (self.stored(row)?, kind_named(&row.kind)) {
                let node = Node {
                    parsed,
                    parent: row.parent.clone(),
                    kind,
                };
                found.insert((*item).to_owned(), node);
            }
        }
        // Thứ chưa từng đổi thì lúc đó cũng như bây giờ.
        for (item, now) in &self.now {
            if !by_item.contains_key(item.as_str()) {
                let node = Node {
                    parsed: Parsed {
                        id: Some(item.clone()),
                        order: Some(now.order),
                        doc: now.written.clone(),
                    },
                    parent: now.parent.clone(),
                    kind: now.kind,
                };
                found.insert(item.clone(), node);
            }
        }
        Ok(found)
    }

    fn git_snapshot(&self, sha: &str) -> Result<HashMap<String, Node>, ApiError> {
        let repo = self
            .repo
            .as_ref()
            .ok_or_else(|| ApiError::refused("workspace này không còn nằm trong repo Git"))?;
        let listed = repo.git.run(
            &[
                "ls-tree",
                "-r",
                "-z",
                "--name-only",
                sha,
                "--",
                "collections",
                "environments",
                "globals.yaml",
            ],
            s1post_git::Limit::default(),
        )?;
        let paths: Vec<String> = String::from_utf8_lossy(&listed)
            .split('\0')
            .filter(|path| kind_of(path).is_some())
            .map(str::to_owned)
            .collect();
        let specs: Vec<String> = paths
            .iter()
            .map(|path| format!("{sha}:{}{path}", repo.prefix))
            .collect();
        let read: Vec<(&String, Parsed)> = paths
            .iter()
            .zip(repo.git.blobs(&specs)?)
            .filter_map(|(path, bytes)| Some((path, parse(path, &bytes?)?)))
            .collect();
        // Folder chứa một file là thư mục của nó, hoặc thư mục trên đó với chính file mô tả folder.
        let groups: HashMap<&str, String> = read
            .iter()
            .filter_map(|(path, parsed)| {
                let (dir, name) = path.rsplit_once('/')?;
                matches!(name, "collection.yaml" | "folder.yaml")
                    .then(|| (dir, item_of(path, parsed)))
            })
            .collect();
        Ok(read
            .iter()
            .filter_map(|(path, parsed)| {
                let (mut dir, name) = path.rsplit_once('/').unwrap_or(("", path));
                if matches!(name, "collection.yaml" | "folder.yaml") {
                    dir = dir.rsplit_once('/').map_or("", |(dir, _)| dir);
                }
                let node = Node {
                    parsed: parsed.clone(),
                    parent: groups.get(dir).cloned(),
                    kind: kind_of(path)?,
                };
                Some((item_of(path, parsed), node))
            })
            .collect())
    }
}

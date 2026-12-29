//! Reads old versions from two sources: the local database and Git.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::PathBuf,
};

use apivo_git::{Commit, Git};
use apivo_local::{ChangeKind, ChangeRow};
use apivo_store::{Doc, Kind, Parsed, Workspace, diff, kind_of, parse_file};

use super::{HistoryAction, MOST, VersionItem, VersionView};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::git::{group_file, homes},
};

/// Most commits read for one list.
const COMMITS: usize = 100;

/// One point in history.
pub(super) enum Point {
    Local(i64),
    Git(String),
}

impl Point {
    pub fn parse(reference: &str) -> Result<Self, ApiError> {
        let wrong = || ApiError::invalid("the history point is not valid");
        match reference.split_once(':').ok_or_else(wrong)? {
            ("local", id) => id.parse().map(Self::Local).map_err(|_| wrong()),
            ("git", id) if !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit()) => {
                Ok(Self::Git(id.to_owned()))
            }
            _ => Err(wrong()),
        }
    }
}

/// An item as it was at a point.
#[derive(Clone)]
pub(super) struct Node {
    pub parsed: Parsed,
    pub parent: Option<String>,
    pub kind: Kind,
}

/// An item right before and right after a change.
pub(super) struct Version {
    pub before: Option<Parsed>,
    pub after: Option<Parsed>,
    /// What contained it in that version.
    pub parent: Option<String>,
}

impl Version {
    /// The content that would be restored: after the change, or for a deletion the last version
    /// before it.
    pub fn kept(&self) -> Option<&Parsed> {
        self.after.as_ref().or(self.before.as_ref())
    }
}

/// The current item, copied to work on outside the workspace lock.
pub(super) struct Now {
    pub written: Doc,
    pub name: String,
    pub parent: Option<String>,
    pub kind: Kind,
    pub order: i64,
    /// Relative to the workspace directory.
    pub path: String,
}

struct Repo {
    git: Git,
    prefix: String,
}

impl Repo {
    /// Commits of everything in the collection or folder `file` describes. Renaming it renames its
    /// directory, so old directories are asked too, or everything inside looks newly created.
    fn group_log(&self, file: &str) -> Result<Vec<Commit>, apivo_git::Error> {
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

    /// ID of the collection or folder holding this file at the commit, or just before when that
    /// commit deleted the container too.
    fn parent_of(&self, sha: &str, path: &str) -> Result<Option<String>, apivo_git::Error> {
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
        return apivo_store::GLOBALS.to_owned();
    }
    let written = parsed.id.clone();
    written.unwrap_or_else(|| apivo_store::id_from(path))
}

/// The type inferred from the text stored in the database.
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
            // When Git cannot be asked, local history remains.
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
        self.now.get(item).is_some_and(|now| now.kind.is_group())
    }

    /// The item and everything that was ever inside it.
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

    /// Versions the app keeps, of one item or the whole workspace.
    pub fn local(&self, id: Option<&str>) -> Result<Vec<VersionView>, ApiError> {
        let rows = self.rows()?;
        let group = id.is_some_and(|id| self.is_group(id));
        let members = id.map(|id| match group {
            true => self.members(id, &rows),
            false => HashSet::from([id.to_owned()]),
        });
        // The first version is only worth showing in that item's own history, for restoring.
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

    /// Commits touching one item, or the whole workspace.
    pub fn git(&self, id: Option<&str>) -> Result<Vec<VersionView>, ApiError> {
        let Some(repo) = &self.repo else {
            return Ok(vec![]);
        };
        let found = match id {
            None => {
                let manifests = [apivo_store::MANIFEST, apivo_store::EARLIER_MANIFEST];
                let own = [&manifests[..], Workspace::ITEM_PATHS.as_slice()].concat();
                repo.git.log(&own, COMMITS, false)
            }
            Some(id) => {
                let Some(now) = self.now.get(id) else {
                    return Ok(vec![]);
                };
                if now.kind.is_group() {
                    repo.group_log(&now.path)
                } else {
                    repo.git.log(&[&now.path], COMMITS, true)
                }
            }
        };
        // A broken repository or slow git still leaves local history.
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
                    kind: Some(shown.doc.kind()),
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
        let gone = || ApiError::not_found("this version is no longer in history");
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
                    apivo_git::Limit::default(),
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

    /// The whole workspace as it was at this point.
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
            // No version from then, or past retention: the oldest one left is the closest. Only
            // things created after that point did not exist then.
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
        // What never changed was then as it is now.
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
            .ok_or_else(|| ApiError::refused("this workspace is no longer in a Git repository"))?;
        let mut args = vec!["ls-tree", "-r", "-z", "--name-only", sha, "--"];
        args.extend(Workspace::ITEM_PATHS);
        let listed = repo.git.run(&args, apivo_git::Limit::default())?;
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
        // The folder holding a file is its directory, or one above with its own folder description
        // file.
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
            .map(|(path, parsed)| {
                let (mut dir, name) = path.rsplit_once('/').unwrap_or(("", path));
                if matches!(name, "collection.yaml" | "folder.yaml") {
                    dir = dir.rsplit_once('/').map_or("", |(dir, _)| dir);
                }
                let node = Node {
                    parsed: parsed.clone(),
                    parent: groups.get(dir).cloned(),
                    kind: parsed.doc.kind(),
                };
                (item_of(path, parsed), node)
            })
            .collect())
    }
}

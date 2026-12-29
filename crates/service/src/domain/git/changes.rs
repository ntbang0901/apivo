//! Files differing from the last commit, grouped by workspace item.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
};

use apivo_git::{FileStatus, Status};
use apivo_runner::Redactor;
use apivo_store::{
    Doc, EARLIER_SHARED_FILE, Kind, Parsed, PartChange, PartChangeKind, SHARED_FILE, diff, id_from,
    kind_of, parse_file,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Repo, is_own, with_repo};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{compare, file::is_env},
    route::Route,
};

pub(super) fn routes() -> Vec<Route> {
    vec![Route::new("git.diff", show)]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ChangeAction {
    Added,
    Changed,
    Removed,
    /// Renamed or moved, possibly edited too.
    Moved,
    Conflict,
}

/// A change: a workspace item, or another file in its directory.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileChange {
    /// Item ID, or the path for a file that is not an item.
    pub key: String,
    pub item: Option<String>,
    pub kind: Option<Kind>,
    pub name: String,
    pub method: Option<String>,
    /// Names of the containing collection and folders.
    pub trail: Vec<String>,
    pub action: ChangeAction,
    /// A file the app wrote, preselected for commit.
    pub own: bool,
    /// Relative to the workspace directory. More than one when renamed or moved.
    pub paths: Vec<String>,
    pub parts: Vec<PartChange>,
    /// One version is broken, so no semantic comparison.
    pub broken: bool,
    /// The current version is broken; committing it hands a broken file to the team.
    pub unreadable: bool,
}

/// One version of an item: at the last commit, or on disk.
pub(super) struct Version {
    pub path: String,
    /// `None` when the file cannot be read.
    pub parsed: Option<Parsed>,
    /// Raw text of a dataset file, since users often comment in it.
    pub written: Option<String>,
}

pub(super) struct Item {
    pub change: FileChange,
    pub old: Option<Version>,
    pub new: Option<Version>,
}

/// The app's temporary files, not something the user wants to see.
fn is_scratch(path: &str) -> bool {
    path.rsplit('/').next().is_some_and(|name| {
        let is_list = name == SHARED_FILE || name == EARLIER_SHARED_FILE;
        !is_list && (name.starts_with(".apivo-") || name.starts_with(".s1post-"))
    })
}

/// Present in the last commit under this name.
fn old_path(file: &FileStatus) -> Option<&str> {
    match (file.index, file.tree) {
        ('A' | '?', _) => None,
        _ => Some(file.from.as_deref().unwrap_or(&file.path)),
    }
}

struct Sides {
    old: BTreeMap<String, Version>,
    new: BTreeMap<String, Version>,
}

pub(super) fn collect(ctx: &Ctx, repo: &Repo, status: &Status) -> Result<Vec<Item>, ApiError> {
    let inside = |path| repo.inside(path).filter(|path| !is_scratch(path));
    let mut items = vec![];
    let mut sides = Sides {
        old: BTreeMap::new(),
        new: BTreeMap::new(),
    };
    let mut olds = vec![];
    let mut conflicts = vec![];
    for file in &status.files {
        let Some(path) = inside(&file.path) else {
            continue;
        };
        if file.conflict {
            conflicts.push(path.to_owned());
            continue;
        }
        let old = old_path(file).and_then(inside);
        let on_disk = repo.root.join(path).is_file();
        if kind_of(path).is_none() {
            let action = match (old, on_disk) {
                (None, _) => ChangeAction::Added,
                (Some(_), false) => ChangeAction::Removed,
                (Some(old), true) if old != path => ChangeAction::Moved,
                _ => ChangeAction::Changed,
            };
            let mut paths = vec![path.to_owned()];
            paths.extend(old.filter(|old| *old != path).map(str::to_owned));
            let mut item = plain(path, action, paths);
            // The first commit takes the ignore list along, so nobody commits keys by accident.
            item.change.own |= status.head.is_none() && path == ".gitignore";
            items.push(item);
            continue;
        }
        if let Some(old) = old {
            olds.push(old.to_owned());
        }
        if on_disk {
            let version = read(path, &fs::read(repo.root.join(path)).unwrap_or_default());
            sides.new.insert(key_of(&version), version);
        }
    }
    let specs: Vec<String> = olds
        .iter()
        .map(|path| format!("HEAD:{}{path}", repo.prefix))
        .collect();
    for (path, bytes) in olds.iter().zip(repo.git.blobs(&specs)?) {
        if let Some(bytes) = bytes {
            let version = read(path, &bytes);
            sides.old.insert(key_of(&version), version);
        }
    }
    match_broken(&mut sides);
    pair(ctx, repo, sides, &mut items)?;
    for path in conflicts {
        items.push(conflicted(ctx, repo, &path)?);
    }
    items.sort_by(|a, b| {
        let place = |item: &Item| {
            (
                !item.change.own,
                item.change.trail.clone(),
                item.change.name.clone(),
            )
        };
        place(a).cmp(&place(b))
    });
    Ok(items)
}

pub(crate) fn method_of(doc: &Doc) -> Option<String> {
    match doc {
        Doc::Request(doc) => Some(doc.method.clone()),
        _ => None,
    }
}

pub(super) fn read(path: &str, bytes: &[u8]) -> Version {
    let kind = kind_of(path);
    let is_dataset = kind == Some(Kind::Dataset);
    Version {
        path: path.to_owned(),
        parsed: kind.and_then(|kind| parse_file(kind, bytes).ok()),
        written: is_dataset.then(|| String::from_utf8_lossy(bytes).into_owned()),
    }
}

/// IDs assigned as when reading the workspace, so a file without an ID still matches itself.
pub(super) fn key_of(version: &Version) -> String {
    if version.path == "globals.yaml" {
        return apivo_store::GLOBALS.to_owned();
    }
    let written = version.parsed.as_ref().and_then(|parsed| parsed.id.clone());
    written.unwrap_or_else(|| id_from(&version.path))
}

fn plain(path: &str, action: ChangeAction, paths: Vec<String>) -> Item {
    let change = FileChange {
        key: path.to_owned(),
        item: None,
        kind: None,
        name: path.to_owned(),
        method: None,
        trail: vec![],
        action,
        own: is_own(path),
        paths,
        parts: vec![],
        broken: false,
        unreadable: false,
    };
    Item {
        change,
        old: None,
        new: None,
    }
}

/// A conflicted entry. The file has Git's markers, so the name comes from our side, or theirs when
/// we deleted it.
fn conflicted(ctx: &Ctx, repo: &Repo, path: &str) -> Result<Item, ApiError> {
    let mut item = plain(path, ChangeAction::Conflict, vec![path.to_owned()]);
    let sides = [2, 3].map(|stage| format!(":{stage}:{}{path}", repo.prefix));
    let Some(parsed) = repo
        .git
        .blobs(&sides)?
        .into_iter()
        .flatten()
        .find_map(|bytes| read(path, &bytes).parsed)
    else {
        return Ok(item);
    };
    let groups = group_names(ctx, repo, std::iter::once(path))?;
    item.change.name = parsed.doc.name().to_owned();
    item.change.kind = Some(parsed.doc.kind());
    item.change.method = method_of(&parsed.doc);
    item.change.trail = trail(path, &groups);
    Ok(item)
}

/// A broken file has no readable ID, so match the other version by path. Otherwise it shows as one
/// item deleted and another added.
fn match_broken(sides: &mut Sides) {
    let Sides { old, new } = sides;
    adopt(new, old);
    adopt(old, new);
}

fn adopt(broken: &mut BTreeMap<String, Version>, whole: &BTreeMap<String, Version>) {
    let lost: Vec<String> = broken
        .iter()
        .filter(|(key, version)| version.parsed.is_none() && !whole.contains_key(*key))
        .map(|(key, _)| key.clone())
        .collect();
    if lost.is_empty() {
        return;
    }
    let at: HashMap<&str, &String> = whole
        .iter()
        .map(|(key, version)| (version.path.as_str(), key))
        .collect();
    for key in lost {
        let Some(known) = at.get(broken[&key].path.as_str()) else {
            continue;
        };
        if !broken.contains_key(*known)
            && let Some(version) = broken.remove(&key)
        {
            broken.insert((*known).clone(), version);
        }
    }
}

fn pair(ctx: &Ctx, repo: &Repo, mut sides: Sides, items: &mut Vec<Item>) -> Result<(), ApiError> {
    let keys: HashSet<String> = sides.old.keys().chain(sides.new.keys()).cloned().collect();
    let pairs: Vec<_> = keys
        .into_iter()
        .map(|key| {
            let (old, new) = (sides.old.remove(&key), sides.new.remove(&key));
            (key, old, new)
        })
        .collect();
    let paths = pairs
        .iter()
        .flat_map(|(_, old, new)| new.iter().chain(old.iter()));
    let groups = group_names(ctx, repo, paths.map(|version| version.path.as_str()))?;
    for (key, old, new) in pairs {
        let Some(shown) = new.as_ref().or(old.as_ref()) else {
            continue;
        };
        let readable = new.iter().chain(&old).find_map(|one| one.parsed.as_ref());
        let doc = readable.map(|parsed| &parsed.doc);
        // For a broken file only its location tells the type.
        let kind = doc.map(Doc::kind).or_else(|| kind_of(&shown.path));
        let name = match doc.map(Doc::name).filter(|name| !name.is_empty()) {
            Some(name) => name.to_owned(),
            None => shown.path.clone(),
        };
        let action = match (&old, &new) {
            (None, _) => ChangeAction::Added,
            (_, None) => ChangeAction::Removed,
            (Some(old), Some(new)) if old.path != new.path => ChangeAction::Moved,
            _ => ChangeAction::Changed,
        };
        let mut files = vec![shown.path.clone()];
        if let Some(old) = old.as_ref().filter(|old| old.path != shown.path) {
            files.push(old.path.clone());
        }
        let change = FileChange {
            item: Some(key.clone()),
            key,
            kind,
            name,
            method: doc.and_then(method_of),
            trail: trail(&shown.path, &groups),
            action,
            own: true,
            paths: files,
            parts: parts(old.as_ref(), new.as_ref()),
            broken: [&old, &new]
                .into_iter()
                .flatten()
                .any(|version| version.parsed.is_none()),
            unreadable: new.as_ref().is_some_and(|new| new.parsed.is_none()),
        };
        items.push(Item { change, old, new });
    }
    Ok(())
}

fn parts(old: Option<&Version>, new: Option<&Version>) -> Vec<PartChange> {
    let parsed = |version: Option<&Version>| version?.parsed.clone();
    let (Some(old), Some(new)) = (parsed(old), parsed(new)) else {
        return vec![];
    };
    let mut parts = diff(&old.doc, &new.doc);
    if old.order != new.order {
        parts.push(PartChange {
            part: "order".into(),
            kind: PartChangeKind::Changed,
            name: None,
            lines: None,
        });
    }
    parts
}

/// Directories of the collections and folders holding a file, outermost first.
pub(crate) fn homes(path: &str) -> Vec<String> {
    let mut parts: Vec<&str> = path.split('/').collect();
    let name = parts.pop().unwrap_or_default();
    // A description file sits in the directory of the item it describes.
    if matches!(name, "collection.yaml" | "folder.yaml") {
        parts.pop();
    }
    if parts.first() != Some(&"collections") {
        return vec![];
    }
    (2..=parts.len())
        .map(|end| parts[..end].join("/"))
        .collect()
}

pub(crate) fn group_file(home: &str) -> String {
    let file = match home.split('/').count() {
        2 => "collection.yaml",
        _ => "folder.yaml",
    };
    format!("{home}/{file}")
}

/// Names of every collection and folder holding these files: from disk, or the last commit when
/// gone.
fn group_names<'a>(
    ctx: &Ctx,
    repo: &Repo,
    paths: impl Iterator<Item = &'a str>,
) -> Result<HashMap<String, String>, ApiError> {
    let mut names = HashMap::new();
    let mut gone = vec![];
    for home in paths.flat_map(homes).collect::<HashSet<_>>() {
        let file = group_file(&home);
        match fs::read(ctx.space()?.root.join(&file)) {
            Ok(bytes) => {
                if let Some(parsed) = read(&file, &bytes).parsed {
                    names.insert(home, parsed.doc.name().to_owned());
                }
            }
            Err(_) => gone.push(home),
        }
    }
    let specs: Vec<String> = gone
        .iter()
        .map(|home| format!("HEAD:{}{}", repo.prefix, group_file(home)))
        .collect();
    for (home, bytes) in gone.into_iter().zip(repo.git.blobs(&specs)?) {
        let parsed = bytes.and_then(|bytes| read(&group_file(&home), &bytes).parsed);
        if let Some(parsed) = parsed {
            names.insert(home, parsed.doc.name().to_owned());
        }
    }
    Ok(names)
}

fn trail(path: &str, names: &HashMap<String, String>) -> Vec<String> {
    let name = |home: String| {
        let slug = || home.rsplit('/').next().unwrap_or_default().to_owned();
        names.get(&home).cloned().unwrap_or_else(slug)
    };
    homes(path).into_iter().map(name).collect()
}

/// The change for `key` right now.
pub(super) fn find(ctx: &Ctx, repo: &Repo, keys: &[String]) -> Result<Vec<Item>, ApiError> {
    let status = repo.git.status()?;
    let wanted: HashSet<&String> = keys.iter().collect();
    let mut found = collect(ctx, repo, &status)?;
    found.retain(|item| wanted.contains(&item.change.key));
    if found.len() < wanted.len() {
        return Err(ApiError::not_found(
            "some changes are gone; the file may have been edited or committed elsewhere",
        ));
    }
    Ok(found)
}

#[derive(Deserialize, TS)]
struct ShowChange {
    key: String,
    /// Also shows secrets typed directly into the request.
    reveal: bool,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ShownChange {
    change: FileChange,
    old: String,
    new: String,
    yaml: bool,
    hidden: bool,
}

/// Other workspace files are compared only when small enough to read.
const READABLE: usize = 256 * 1024;

fn text_of(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    (bytes.len() <= READABLE && !text.contains('\0')).then(|| text.to_owned())
}

async fn show(ctx: Ctx, params: ShowChange) -> Result<ShownChange, ApiError> {
    with_repo(&ctx, move |ctx, repo| {
        let item = find(ctx, &repo, std::slice::from_ref(&params.key))?.remove(0);
        let mut hidden = false;
        let mut side = |version: &Option<Version>| -> Result<Option<String>, ApiError> {
            let Some(parsed) = version.as_ref().and_then(|version| version.parsed.as_ref()) else {
                return Ok(None);
            };
            let (text, covered) = compare::shown(&parsed.doc, params.reveal)?;
            hidden |= covered;
            Ok(Some(text))
        };
        let (old, new) = (side(&item.old)?, side(&item.new)?);
        let yaml = old.is_some() || new.is_some();
        let (old, new) = if yaml && !item.change.broken {
            (old.unwrap_or_default(), new.unwrap_or_default())
        } else {
            let (old, new) = raw(&repo, &item)?;
            let mut cover = |text: String| {
                let covered = Redactor::new().body(&text);
                hidden |= covered != text;
                if params.reveal { text } else { covered }
            };
            (cover(old), cover(new))
        };
        Ok(ShownChange {
            change: item.change,
            old,
            new,
            yaml,
            hidden,
        })
    })
    .await
}

/// File text, for things without semantic comparison.
fn raw(repo: &Repo, item: &Item) -> Result<(String, String), ApiError> {
    let path = &item.change.paths[0];
    if item.change.paths.iter().any(|path| is_env(path)) {
        return Err(ApiError::refused(
            ".env files often hold secret keys, so the app does not show their content",
        ));
    }
    let old_path = item.change.paths.last().unwrap_or(path);
    let old = repo
        .git
        .blobs(&[format!("HEAD:{}{old_path}", repo.prefix)])?
        .remove(0);
    let new = fs::read(repo.root.join(path)).ok();
    let read = |bytes: Option<Vec<u8>>| match bytes {
        None => Ok(String::new()),
        Some(bytes) => text_of(&bytes).ok_or_else(|| {
            ApiError::refused("this file is not text, or is too large to compare here")
        }),
    };
    Ok((read(old)?, read(new)?))
}

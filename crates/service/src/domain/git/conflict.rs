//! Conflicts shown per item: three-way merge by field, merging on its own where nothing clashes.

use std::{
    collections::{BTreeMap, HashMap},
    fs,
};

use s1post_git::{Limit, Unfinished};
use s1post_store::{Doc, Kind, Merged, Parsed, file_text_after, kind_of, merge};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{
    Repo,
    changes::{self, Version},
    free_path, with_repo,
};
use crate::{ApiError, ctx::Ctx, domain::compare, route::Nothing, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("git.conflicts", list),
        Route::new("git.resolve", resolve),
        Route::new("git.markResolved", mark),
        Route::new("git.finish", finish),
        Route::new("git.abort", abort),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
enum ConflictSide {
    Mine,
    Theirs,
}

/// An item or file git could not merge itself.
struct Unmerged {
    key: String,
    /// Base, mine, theirs.
    sides: [Option<Version>; 3],
}

const BASE: usize = 0;
const MINE: usize = 1;
const THEIRS: usize = 2;

impl Unmerged {
    fn paths(&self) -> Vec<&str> {
        let mut paths: Vec<&str> = self
            .sides
            .iter()
            .flatten()
            .map(|side| &*side.path)
            .collect();
        paths.sort_unstable();
        paths.dedup();
        paths
    }

    /// Where the file will be after merging: follows the side that renamed or moved it.
    fn target(&self) -> &str {
        let path = |side: usize| self.sides[side].as_ref().map(|version| &*version.path);
        let base = path(BASE);
        let moved = [path(MINE), path(THEIRS)]
            .into_iter()
            .flatten()
            .find(|path| Some(*path) != base);
        moved
            .or(path(MINE))
            .or(path(THEIRS))
            .or(base)
            .unwrap_or_default()
    }

    fn parsed(&self, side: usize) -> Option<&Parsed> {
        self.sides[side].as_ref()?.parsed.as_ref()
    }

    /// Both remaining sides are semantically readable.
    fn is_readable(&self) -> bool {
        self.sides
            .iter()
            .flatten()
            .all(|side| side.parsed.is_some())
    }

    /// The field merge. `None` when a side is missing or unreadable.
    fn merged(&self) -> Option<(Doc, Vec<String>)> {
        let (mine, theirs) = (self.parsed(MINE)?, self.parsed(THEIRS)?);
        if !self.is_readable() {
            return None;
        }
        let base = match self.parsed(BASE) {
            Some(base) => base.doc.clone(),
            None => blank(&mine.doc)?,
        };
        let mut merged = merge(&base, &mine.doc, &theirs.doc).ok()?;
        part_names(&mut merged, &mine.doc, &theirs.doc);
        // Names already duplicated on both sides cannot be chosen per field.
        if let Doc::Dataset(doc) = &merged.doc
            && merged.conflicts.is_empty()
            && doc.name_clash().is_some()
        {
            return None;
        }
        Some((merged.doc, merged.conflicts))
    }

    /// File content after merging into `doc`.
    fn text(&self, doc: &Doc) -> Result<String, ApiError> {
        let written = |side: usize| self.sides[side].as_ref()?.written.as_deref();
        let before: Vec<&str> = [written(MINE), written(THEIRS)]
            .into_iter()
            .flatten()
            .collect();
        Ok(file_text_after(&self.key, self.order(), doc, &before)?)
    }

    /// List order follows the side that changed it.
    fn order(&self) -> i64 {
        let order = |side: usize| self.parsed(side).and_then(|parsed| parsed.order);
        let changed = [order(MINE), order(THEIRS)]
            .into_iter()
            .flatten()
            .find(|found| Some(*found) != order(BASE));
        changed.or(order(MINE)).or(order(THEIRS)).unwrap_or(0)
    }
}

/// Both sides adding a same-named source or view would merge into a dataset that cannot be saved.
/// The user must then choose, as with differing edits.
fn part_names(merged: &mut Merged, mine: &Doc, theirs: &Doc) {
    let (Doc::Dataset(doc), Doc::Dataset(mine), Doc::Dataset(theirs)) =
        (&mut merged.doc, mine, theirs)
    else {
        return;
    };
    if doc.name_clash().is_none() {
        return;
    }
    let mut ask = |part: &str| {
        if !merged.conflicts.iter().any(|known| known == part) {
            merged.conflicts.push(part.to_owned());
        }
    };
    if mine.sources != theirs.sources {
        doc.sources.clone_from(&mine.sources);
        ask("sources");
    }
    if mine.views != theirs.views {
        doc.views.clone_from(&mine.views);
        ask("views");
    }
}

/// An empty item of the same type, the base when both sides added it.
fn blank(like: &Doc) -> Option<Doc> {
    let kind = serde_json::to_value(like.kind()).ok()?;
    serde_json::from_value(serde_json::json!({ "kind": kind })).ok()
}

/// What awaits resolution, grouped by ID so a renamed item is still one entry.
fn unmerged(repo: &Repo) -> Result<Vec<Unmerged>, ApiError> {
    let out = repo.git.run(&["ls-files", "-u", "-z"], Limit::default())?;
    // Each entry is `mode sha stage\tpath`.
    let entries: Vec<(String, usize, String)> = String::from_utf8_lossy(&out)
        .split('\0')
        .filter_map(|entry| {
            let (head, path) = entry.split_once('\t')?;
            let mut words = head.split(' ').skip(1);
            let sha = words.next()?.to_owned();
            let stage: usize = words.next()?.parse().ok()?;
            Some((sha, stage, path.to_owned()))
        })
        .collect();
    let specs: Vec<String> = entries.iter().map(|(sha, ..)| sha.clone()).collect();
    // During a rebase "ours" is the commit being replayed; git calls it theirs.
    let swapped = repo.git.unfinished() == Some(Unfinished::Rebase);
    let mut found: BTreeMap<String, Unmerged> = BTreeMap::new();
    let mut at_path: HashMap<String, String> = HashMap::new();
    for ((_, stage, path), bytes) in entries.iter().zip(repo.git.blobs(&specs)?) {
        let Some(bytes) = bytes else { continue };
        let version = changes::read(path, &bytes);
        let key = match &version.parsed {
            Some(_) => changes::key_of(&version),
            None => at_path.get(path).unwrap_or(path).clone(),
        };
        at_path.entry(path.clone()).or_insert_with(|| key.clone());
        let side = match (stage, swapped) {
            (1, _) => BASE,
            (2, false) | (3, true) => MINE,
            _ => THEIRS,
        };
        let one = found.entry(key.clone()).or_insert(Unmerged {
            key,
            sides: [None, None, None],
        });
        one.sides[side] = Some(version);
    }
    Ok(found.into_values().collect())
}

fn remove_file(repo: &Repo, path: &str) -> Result<(), ApiError> {
    repo.git.run(
        &["rm", "--cached", "-q", "--ignore-unmatch", "--", path],
        Limit::default(),
    )?;
    let _ = fs::remove_file(repo.root.join(path));
    Ok(())
}

fn add(repo: &Repo, path: &str) -> Result<(), ApiError> {
    repo.git.run(&["add", "-A", "--", path], Limit::default())?;
    Ok(())
}

fn write(repo: &Repo, path: &str, text: &str) -> Result<(), ApiError> {
    let full = repo.root.join(path);
    let failed =
        |error: std::io::Error| ApiError::refused(format!("could not write {path}: {error}"));
    if let Some(dir) = full.parent() {
        fs::create_dir_all(dir).map_err(failed)?;
    }
    fs::write(full, text).map_err(failed)
}

/// Writes the chosen version to one place and tells git it is resolved.
fn keep(repo: &Repo, one: &Unmerged, doc: Option<&Doc>) -> Result<(), ApiError> {
    let target = one.target().to_owned();
    for path in one.paths() {
        if doc.is_none() || path != target {
            remove_file(repo, path)?;
        }
    }
    if let Some(doc) = doc {
        write(repo, &target, &one.text(doc)?)?;
        add(repo, &target)?;
    }
    Ok(())
}

/// Two people added different items with the same file name: keep both.
fn part_twins(repo: &Repo, all: &[Unmerged]) -> Result<u32, ApiError> {
    let only = |one: &Unmerged, side: usize| {
        one.sides[BASE].is_none() && one.sides[side].is_some() && one.sides[3 - side].is_none()
    };
    let mut parted = 0;
    for mine in all.iter().filter(|one| only(one, MINE)) {
        let Some(theirs) = all
            .iter()
            .find(|one| only(one, THEIRS) && one.target() == mine.target())
        else {
            continue;
        };
        let (Some(my), Some(their)) = (mine.parsed(MINE), theirs.parsed(THEIRS)) else {
            continue;
        };
        let path = mine.target();
        let free = free_path(&repo.root, path);
        write(repo, path, &mine.text(&my.doc)?)?;
        write(repo, &free, &theirs.text(&their.doc)?)?;
        add(repo, path)?;
        add(repo, &free)?;
        parted += 1;
    }
    Ok(parted)
}

/// Merges what can be merged, then finishes if nothing is left to ask. Returns items merged and
/// places left.
pub(super) fn settle(ctx: &Ctx, repo: &Repo) -> Result<(u32, u32), ApiError> {
    let mut merged = 0;
    // A rebase stops at each commit, so one round per commit.
    for _ in 0..1000 {
        let all = unmerged(repo)?;
        merged += part_twins(repo, &all)?;
        for one in unmerged(repo)? {
            if let Some((doc, conflicts)) = one.merged()
                && conflicts.is_empty()
            {
                keep(repo, &one, Some(&doc))?;
                merged += 1;
            }
        }
        let left = waiting(repo)?;
        if left > 0 || repo.git.unfinished().is_none() {
            ctx.space()?.edit(&ctx.app, |files| files.reload())?;
            return Ok((merged, left));
        }
        advance(repo)?;
    }
    Ok((merged, waiting(repo)?))
}

/// Files still conflicted, outside the workspace too.
fn waiting(repo: &Repo) -> Result<u32, ApiError> {
    let status = repo.git.status()?;
    let left = status.files.iter().filter(|file| file.conflict).count();
    Ok(u32::try_from(left).unwrap_or(u32::MAX))
}

/// Commits the merge, or continues the rebase.
fn advance(repo: &Repo) -> Result<(), ApiError> {
    let args: &[&str] = match repo.git.unfinished() {
        Some(Unfinished::Rebase) => &["rebase", "--continue"],
        Some(Unfinished::CherryPick) => &["cherry-pick", "--continue"],
        Some(Unfinished::Revert) => &["revert", "--continue"],
        Some(Unfinished::Merge) => &["commit", "--no-edit", "-q"],
        None => return Ok(()),
    };
    match repo.git.run(args, Limit::writing()) {
        Ok(_) => Ok(()),
        // A clash in the next rebase step is not an error.
        Err(_) if waiting(repo)? > 0 => Ok(()),
        Err(error) => Err(error.into()),
    }
}

#[derive(Serialize, TS)]
struct ConflictField {
    /// Key in the file, such as `url` or `headers`.
    part: String,
    base: String,
    mine: String,
    theirs: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct GitConflict {
    key: String,
    path: String,
    name: String,
    kind: Option<Kind>,
    /// Fields both sides changed differently.
    fields: Vec<ConflictField>,
    /// The side that deleted, when the other edited.
    deleted: Option<ConflictSide>,
    /// Cannot compare by field: take a whole side or edit by hand.
    whole: bool,
    hidden: bool,
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<GitConflict>, ApiError> {
    with_repo(&ctx, |_, repo| unmerged(&repo)?.iter().map(view).collect()).await
}

fn view(one: &Unmerged) -> Result<GitConflict, ApiError> {
    let path = one.target().to_owned();
    let shown = [MINE, THEIRS, BASE]
        .into_iter()
        .find_map(|side| one.parsed(side));
    let merged = one.merged();
    let mut hidden = false;
    let mut values = |side: usize| -> Result<Map<String, Value>, ApiError> {
        let Some(parsed) = one.parsed(side) else {
            return Ok(Map::new());
        };
        let covered = compare::cover(&parsed.doc)?;
        hidden |= covered != parsed.doc;
        match serde_json::to_value(covered)? {
            Value::Object(map) => Ok(map),
            _ => Ok(Map::new()),
        }
    };
    let sides = [values(BASE)?, values(MINE)?, values(THEIRS)?];
    let fields = merged
        .iter()
        .flat_map(|(_, conflicts)| conflicts)
        .map(|part| {
            let text = |side: usize| sides[side].get(part).map(readable).unwrap_or_default();
            ConflictField {
                part: part.clone(),
                base: text(BASE),
                mine: text(MINE),
                theirs: text(THEIRS),
            }
        });
    let deleted = match (&one.sides[MINE], &one.sides[THEIRS]) {
        (None, Some(_)) => Some(ConflictSide::Mine),
        (Some(_), None) => Some(ConflictSide::Theirs),
        _ => None,
    };
    Ok(GitConflict {
        key: one.key.clone(),
        name: shown
            .map(|parsed| parsed.doc.name().to_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| path.clone()),
        kind: shown
            .map(|parsed| parsed.doc.kind())
            .or_else(|| kind_of(&path)),
        fields: fields.collect(),
        deleted,
        whole: deleted.is_none() && merged.is_none(),
        path,
        hidden,
    })
}

fn readable(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        value => serde_json::to_string_pretty(value).unwrap_or_default(),
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ResolveConflict {
    key: String,
    /// The side chosen for each clashing field.
    #[serde(default)]
    choices: BTreeMap<String, ConflictSide>,
    /// Takes a whole side, even when that side deleted.
    side: Option<ConflictSide>,
}

#[derive(Serialize, TS)]
struct ConflictsLeft {
    /// Places still to resolve.
    left: u32,
}

fn pick(repo: &Repo, key: &str) -> Result<Unmerged, ApiError> {
    unmerged(repo)?
        .into_iter()
        .find(|one| one.key == key)
        .ok_or_else(|| ApiError::not_found("this conflict has already been resolved"))
}

async fn resolve(ctx: Ctx, params: ResolveConflict) -> Result<ConflictsLeft, ApiError> {
    with_repo(&ctx, move |ctx, repo| {
        let one = pick(&repo, &params.key)?;
        match params.side {
            Some(side) => take(&repo, &one, side)?,
            None => combine(&repo, &one, &params.choices)?,
        }
        ctx.space()?.edit(&ctx.app, |files| files.reload())?;
        Ok(ConflictsLeft {
            left: waiting(&repo)?,
        })
    })
    .await
}

fn take(repo: &Repo, one: &Unmerged, side: ConflictSide) -> Result<(), ApiError> {
    let wanted = match side {
        ConflictSide::Mine => MINE,
        ConflictSide::Theirs => THEIRS,
    };
    match (&one.sides[wanted], one.parsed(wanted)) {
        (None, _) => keep(repo, one, None),
        (Some(_), Some(parsed)) => keep(repo, one, Some(&parsed.doc)),
        // Without a semantic reading, take that side's whole file.
        (Some(version), None) => {
            let swapped = repo.git.unfinished() == Some(Unfinished::Rebase);
            let flag = match (side, swapped) {
                (ConflictSide::Mine, false) | (ConflictSide::Theirs, true) => "--ours",
                _ => "--theirs",
            };
            repo.git
                .run(&["checkout", flag, "--", &version.path], Limit::default())?;
            add(repo, &version.path)
        }
    }
}

fn combine(
    repo: &Repo,
    one: &Unmerged,
    choices: &BTreeMap<String, ConflictSide>,
) -> Result<(), ApiError> {
    let (Some((doc, conflicts)), Some(theirs)) = (one.merged(), one.parsed(THEIRS)) else {
        return Err(ApiError::refused(
            "this one cannot be merged field by field. Choose one side instead",
        ));
    };
    if conflicts.iter().any(|part| !choices.contains_key(part)) {
        return Err(ApiError::invalid("some fields still have no side chosen"));
    }
    let (mut doc, theirs) = (
        serde_json::to_value(doc)?,
        serde_json::to_value(&theirs.doc)?,
    );
    if let (Some(doc), Some(theirs)) = (doc.as_object_mut(), theirs.as_object()) {
        for (part, _) in choices
            .iter()
            .filter(|(_, side)| **side == ConflictSide::Theirs)
        {
            match theirs.get(part) {
                Some(value) => drop(doc.insert(part.clone(), value.clone())),
                None => drop(doc.remove(part)),
            }
        }
    }
    keep(repo, one, Some(&serde_json::from_value(doc)?))
}

#[derive(Deserialize, TS)]
struct MarkResolved {
    key: String,
}

/// The user edited the file by hand and reports it done.
async fn mark(ctx: Ctx, params: MarkResolved) -> Result<ConflictsLeft, ApiError> {
    with_repo(&ctx, move |_, repo| {
        let one = pick(&repo, &params.key)?;
        for path in one.paths() {
            let Ok(bytes) = fs::read(repo.root.join(path)) else {
                continue;
            };
            let text = String::from_utf8_lossy(&bytes);
            if text
                .lines()
                .any(|line| line.starts_with("<<<<<<<") || line.starts_with(">>>>>>>"))
            {
                return Err(ApiError::refused(format!(
                    "{path} still has Git's <<<<<<< markers. Fix them all before marking it resolved"
                )));
            }
            if kind_of(path).is_some() && changes::read(path, &bytes).parsed.is_none() {
                return Err(ApiError::refused(format!(
                    "{path} cannot be read yet. Open the file editor to see which line is wrong"
                )));
            }
        }
        for path in one.paths() {
            add(&repo, path)?;
        }
        Ok(ConflictsLeft {
            left: waiting(&repo)?,
        })
    })
    .await
}

async fn finish(ctx: Ctx, _: Nothing) -> Result<ConflictsLeft, ApiError> {
    with_repo(&ctx, |ctx, repo| {
        if waiting(&repo)? > 0 {
            return Err(ApiError::refused("some conflicts are still unresolved"));
        }
        advance(&repo)?;
        let (_, left) = settle(ctx, &repo)?;
        Ok(ConflictsLeft { left })
    })
    .await
}

/// Aborts the merge, restoring every file.
async fn abort(ctx: Ctx, _: Nothing) -> Result<(), ApiError> {
    with_repo(&ctx, |ctx, repo| {
        let command = match repo.git.unfinished() {
            Some(Unfinished::Merge) => "merge",
            Some(Unfinished::Rebase) => "rebase",
            Some(Unfinished::CherryPick) => "cherry-pick",
            Some(Unfinished::Revert) => "revert",
            None => return Err(ApiError::refused("no merge is in progress")),
        };
        repo.git.run(&[command, "--abort"], Limit::writing())?;
        ctx.space()?.edit(&ctx.app, |files| files.reload())?;
        Ok(())
    })
    .await
}

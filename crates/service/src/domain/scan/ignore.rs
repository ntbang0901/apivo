//! The workspace's scan list file: values declared not secret.

use std::{
    collections::BTreeSet,
    fs, io,
    path::{Component, Path},
};

use apivo_git::{Git, Limit};
use apivo_scan::Ignores;
use apivo_shared::scan::drop_other_list;
pub(super) use apivo_shared::scan::read_ignores as read;
use apivo_store::{
    EARLIER_SHARED_FILE, SHARED_FILE, kind_of, parse_file, shared_file_in, write_atomically,
};
use serde::Deserialize;
use ts_rs::TS;

use super::{ScanItem, docs, spots};
use crate::{ApiError, AppEvent, ctx::Ctx};

/// Writes the list. The team shares this file, so if the repository ignores it (the `.apivo-*`
/// temporary file pattern) add an exception.
pub(super) fn write(ctx: &Ctx, root: &Path, ignores: &Ignores) -> Result<(), ApiError> {
    let name = shared_file_in(root);
    if ignores.ignored.is_empty() {
        // With nothing left to remember, return the workspace to before any value was ignored. A
        // list under the other name would otherwise come back into force.
        for name in [SHARED_FILE, EARLIER_SHARED_FILE] {
            match fs::remove_file(root.join(name)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    return Err(ApiError::refused(format!(
                        "could not write the {name} file: {error}"
                    )));
                }
                _ => {}
            }
        }
        return Ok(());
    }
    write_atomically(&root.join(name), &ignores.to_text())?;
    drop_other_list(root, ignores)
        .map_err(|error| ApiError::refused(format!("could not write the {name} file: {error}")))?;
    let git = Git::new(root).with_config(ctx.app.git_config());
    // `check-ignore` fails when git is forced to read paths literally, so ask through the list of
    // ignored files.
    let ignored = [
        "ls-files",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--",
    ];
    let is_hidden = Git::repo_of(root).is_some()
        && git
            .run(&[&ignored[..], &[name]].concat(), Limit::default())
            .is_ok_and(|listed| !listed.is_empty());
    if is_hidden {
        let path = root.join(".gitignore");
        let mut text = fs::read_to_string(&path).unwrap_or_default();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("!{name}\n"));
        write_atomically(&path, &text)?;
    }
    Ok(())
}

/// Points at one finding without repeating the value.
#[derive(Clone, Deserialize, TS)]
pub(super) struct ScanSpotRef {
    pub item: String,
    pub pointer: String,
    pub from: u32,
}

/// That place in the item's current version. If the content changed, report an error rather than
/// guess.
pub(super) fn at<'a>(
    spots: &'a [(String, spots::Spot)],
    place: &ScanSpotRef,
) -> Result<&'a spots::Spot, ApiError> {
    let found = spots.iter().find(|(item, spot)| {
        item == &place.item && spot.pointer == place.pointer && spot.from == place.from
    });
    found.map(|(_, spot)| spot).ok_or_else(|| {
        ApiError::refused(
            "this place changed and no longer holds a secret. Check again, then continue",
        )
    })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct IgnoreParams {
    items: Vec<ScanItem>,
    places: Vec<ScanSpotRef>,
    reason: Option<String>,
    /// Removes them from the list, to undo.
    undo: Option<bool>,
}

/// Content of a workspace file that is not an item, such as `README.md`.
fn text_of(root: &Path, path: &str) -> Option<String> {
    let inside = Path::new(path);
    let is_inside = inside
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    is_inside
        .then(|| fs::read_to_string(root.join(inside)).ok())
        .flatten()
}

/// Adds or removes the values at these places in the workspace's ignore list.
pub(super) async fn ignore(ctx: Ctx, params: IgnoreParams) -> Result<(), ApiError> {
    let scanner = ctx.secret_scanner().await?;
    let root = ctx.space()?.root.clone();
    let mut found = vec![];
    for (item, doc) in docs(&ctx, params.items).await? {
        let spots = spots::spots(&scanner, &doc)?;
        found.extend(spots.into_iter().map(|spot| (item.clone(), spot)));
    }
    let files: BTreeSet<&str> = params
        .places
        .iter()
        .filter(|place| place.pointer.is_empty())
        .map(|place| place.item.as_str())
        .collect();
    for path in files {
        let text = text_of(&root, path).unwrap_or_default();
        let mut spots = spots::spots_in_text(&scanner, path, &text);
        // For a file read as an item, only its comments are addressed by path.
        let parsed = kind_of(path).and_then(|kind| parse_file(kind, text.as_bytes()).ok());
        if let Some(parsed) = parsed {
            spots.extend(spots::spots_in_comments(&scanner, &text, &parsed.doc)?);
        }
        found.extend(spots.into_iter().map(|spot| (path.to_owned(), spot)));
    }
    let mut ignores = read(&root)?;
    let is_undo = params.undo == Some(true);
    let reason = params.reason.unwrap_or_default();
    let salt = ctx.scan_salt()?;
    let workspace = ctx.space()?.id.clone();
    let mut keys = vec![];
    for place in &params.places {
        let spot = at(&found, place)?;
        let named = spot.place(&place.item);
        if is_undo {
            ignores.remove(spot.value(), &named);
        } else {
            ignores.add(spot.value(), &named, &reason);
        }
        keys.push(spot.key(&salt, &workspace, &place.item));
    }
    write(&ctx, &root, &ignores)?;
    ctx.db().set_scan_ignored(&workspace, &keys, !is_undo)?;
    ctx.emit(AppEvent::ScanChanged);
    Ok(())
}

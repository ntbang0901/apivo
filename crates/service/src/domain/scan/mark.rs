//! Records how each value was handled.

use apivo_store::{EARLIER_SHARED_FILE, SHARED_FILE};
use serde::Deserialize;
use ts_rs::TS;

use super::{ignore, page::ScanStatus, run::items};
use crate::{ApiError, AppEvent, ErrorCode, ctx::Ctx};

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct MarkParams {
    keys: Vec<String>,
    status: ScanStatus,
    reason: Option<String>,
}

/// Records how it was handled. "Not a secret" and "reopen" also edit each workspace's ignore list.
pub(super) async fn mark(ctx: Ctx, params: MarkParams) -> Result<(), ApiError> {
    let reason = params.reason.unwrap_or_default();
    match params.status {
        ScanStatus::Ignored => relist(&ctx, &params.keys, Some(&reason)).await?,
        ScanStatus::New => relist(&ctx, &params.keys, None).await?,
        ScanStatus::Stored | ScanStatus::Revoked | ScanStatus::Accepted => {}
    }
    ctx.db()
        .set_scan_status(&params.keys, params.status.saved(), &reason)?;
    ctx.app.emit(None, AppEvent::ScanChanged);
    Ok(())
}

/// Adds the values to the ignore list of the workspaces holding them, or removes them when `reason`
/// is `None`.
async fn relist(ctx: &Ctx, keys: &[String], reason: Option<&str>) -> Result<(), ApiError> {
    let salt = ctx.scan_salt()?;
    let known = ctx.db().workspaces()?;
    let mut places = vec![];
    for key in keys {
        places.extend(ctx.db().scan_places(key)?);
    }
    let mut roots: Vec<(String, String)> = places
        .iter()
        .filter_map(|row| {
            let workspace = known.iter().find(|one| one.id == row.workspace)?;
            Some((workspace.id.clone(), workspace.path.clone()))
        })
        .collect();
    roots.sort();
    roots.dedup();
    let mut opened = vec![];
    let mut secrets = vec![];
    for (id, root) in roots {
        let there = ctx.at(Some(root)).await?;
        secrets.extend(there.known_secrets().await?);
        opened.push((id, there));
    }
    for (id, there) in opened {
        let scanner = there.secret_scanner_with(secrets.clone())?;
        let root = there.space()?.root.clone();
        let mut ignores = ignore::read(&root)?;
        let mut touched = vec![];
        for item in there.files(items).await? {
            if !places
                .iter()
                .any(|row| row.workspace == id && row.item == item.id)
            {
                continue;
            }
            for spot in item.spots(&scanner)? {
                let key = spot.key(&salt, &id, &item.id);
                if !keys.contains(&key) {
                    continue;
                }
                let place = item.place(&spot);
                match reason {
                    Some(reason) => ignores.add(spot.value(), &place, reason),
                    None => ignores.remove(spot.value(), &place),
                }
                touched.push(key);
            }
        }
        if reason.is_some() && touched.is_empty() {
            return Err(ApiError::new(
                ErrorCode::Conflict,
                "these places changed since the last scan. Scan again, then continue",
            ));
        }
        // With nothing to remove, create no new file in the workspace.
        let has_list = [SHARED_FILE, EARLIER_SHARED_FILE]
            .iter()
            .any(|name| root.join(name).exists());
        if reason.is_some() || has_list {
            ignore::write(&there, &root, &ignores)?;
        }
        ctx.db().set_scan_ignored(&id, &touched, reason.is_some())?;
    }
    Ok(())
}

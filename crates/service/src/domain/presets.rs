//! Frequently used header sets, stored in `s1post.yaml` so the team shares them.

use std::collections::HashSet;

use s1post_shared::presets::add_missing;
use s1post_store::{HeaderPreset, Manifest, StoreError, Workspace, new_id};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    domain::scan::refuse_new_secrets_in_preset,
    route::{Nothing, Route},
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("presets.list", list),
        Route::new("presets.save", save),
        Route::new("presets.remove", remove),
    ]
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<HeaderPreset>, ApiError> {
    ctx.files(|files| {
        files.reload_manifest()?;
        let mut presets = files.manifest().header_presets.clone();
        name_apart(&mut presets);
        Ok::<_, StoreError>(presets)
    })
    .await
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SavePreset {
    /// An empty ID is a new preset.
    preset: HeaderPreset,
    /// Position of a new preset, to put a just deleted one back where it was.
    at: Option<usize>,
}

async fn save(ctx: Ctx, params: SavePreset) -> Result<Vec<HeaderPreset>, ApiError> {
    let SavePreset { mut preset, at } = params;
    preset.name = preset.name.trim().to_owned();
    preset
        .headers
        .retain(|header| !header.name.trim().is_empty());
    if preset.name.is_empty() {
        return Err(ApiError::invalid("the preset needs a name"));
    }
    if preset.headers.is_empty() {
        return Err(ApiError::invalid("the preset has no headers"));
    }
    // Restoring a just deleted preset adds nothing new to the file.
    if at.is_none() {
        let saved = list(ctx.clone(), Nothing {}).await?;
        let old = saved.iter().find(|one| one.id == preset.id);
        let old = old.map_or(&[][..], |one| &one.headers);
        refuse_new_secrets_in_preset(&ctx, old, &preset.headers).await?;
    }
    change(&ctx, move |presets| {
        let name = preset.name.to_lowercase();
        let taken =
            |other: &HeaderPreset| other.id != preset.id && other.name.to_lowercase() == name;
        if presets.iter().any(taken) {
            return Err(ApiError::invalid(format!(
                "a preset named \"{}\" already exists; choose another name",
                preset.name
            )));
        }
        match presets.iter_mut().find(|other| other.id == preset.id) {
            Some(old) => *old = preset,
            None => {
                if preset.id.is_empty() {
                    preset.id = new_id();
                }
                let at = at.unwrap_or(presets.len()).min(presets.len());
                presets.insert(at, preset);
            }
        }
        Ok(presets.clone())
    })
    .await
}

#[derive(Deserialize, TS)]
struct RemovePreset {
    id: String,
}

#[derive(Serialize, TS)]
struct RemovedPreset {
    preset: HeaderPreset,
    at: usize,
}

/// Returns the deleted preset, enough to undo. `null` when it was already gone.
async fn remove(ctx: Ctx, params: RemovePreset) -> Result<Option<RemovedPreset>, ApiError> {
    change(&ctx, move |presets| {
        let at = presets.iter().position(|one| one.id == params.id);
        Ok(at.map(|at| RemovedPreset {
            preset: presets.remove(at),
            at,
        }))
    })
    .await
}

/// Carries every preset of one workspace to another.
pub(crate) async fn carry(from: &Ctx, to: &Ctx) -> Result<Vec<String>, ApiError> {
    let coming = list(from.clone(), Nothing {}).await?;
    if coming.is_empty() {
        return Ok(vec![]);
    }
    change(to, move |presets| Ok(add_missing(presets, &coming))).await
}

/// Removes the presets [`carry`] just added.
pub(crate) async fn drop_added(ctx: &Ctx, ids: &[String]) -> Result<(), ApiError> {
    if ids.is_empty() {
        return Ok(());
    }
    let ids = ids.to_vec();
    change(ctx, move |presets| {
        presets.retain(|preset| !ids.contains(&preset.id));
        Ok(())
    })
    .await
}

/// A hand-written preset may lack an ID or copy another's. Editing or deleting by it would hit the
/// wrong one, so give it an ID that every read computes the same.
fn name_apart(presets: &mut [HeaderPreset]) {
    let mut seen = HashSet::new();
    for (index, preset) in presets.iter_mut().enumerate() {
        if preset.id.is_empty() || !seen.insert(preset.id.clone()) {
            preset.id = format!("{index} {}", preset.name);
            seen.insert(preset.id.clone());
        }
    }
}

/// Edits the preset list on the latest `s1post.yaml`, keeping what Git just pulled.
async fn change<T: Send + 'static>(
    ctx: &Ctx,
    edit: impl FnOnce(&mut Vec<HeaderPreset>) -> Result<T, ApiError> + Send + 'static,
) -> Result<T, ApiError> {
    let done = ctx
        .files(move |files: &mut Workspace| {
            files.reload_manifest()?;
            let mut manifest = Manifest::clone(files.manifest());
            name_apart(&mut manifest.header_presets);
            let done = edit(&mut manifest.header_presets);
            if done.is_ok() && manifest != *files.manifest() {
                files.set_manifest(manifest)?;
            }
            Ok::<_, StoreError>(done)
        })
        .await??;
    ctx.emit(AppEvent::WorkspaceChanged);
    Ok(done)
}

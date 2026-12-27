//! Nhóm header hay dùng, lưu trong `s1post.yaml` để cả nhóm có chung.

use std::collections::HashSet;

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
    /// ID trống là mẫu mới.
    preset: HeaderPreset,
    /// Chỗ đứng của mẫu mới, để đưa lại mẫu vừa xóa vào đúng chỗ cũ.
    at: Option<usize>,
}

async fn save(ctx: Ctx, params: SavePreset) -> Result<Vec<HeaderPreset>, ApiError> {
    let SavePreset { mut preset, at } = params;
    preset.name = preset.name.trim().to_owned();
    preset
        .headers
        .retain(|header| !header.name.trim().is_empty());
    if preset.name.is_empty() {
        return Err(ApiError::invalid("chưa đặt tên cho mẫu"));
    }
    if preset.headers.is_empty() {
        return Err(ApiError::invalid("mẫu chưa có header nào"));
    }
    // Đưa lại mẫu vừa xóa thì không thêm gì mới vào file.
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
                "đã có mẫu tên \"{}\", hãy đặt tên khác",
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

/// Trả về mẫu vừa xóa, đủ để hoàn tác. `null` khi nó không còn từ trước.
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

/// Thêm mẫu từ nơi khác. Mẫu đã có y hệt thì bỏ qua, trùng tên mà khác nội dung thì đánh số. Trả về ID
/// của những mẫu đã thêm.
pub(crate) fn add_missing(
    presets: &mut Vec<HeaderPreset>,
    incoming: &[HeaderPreset],
) -> Vec<String> {
    let mut added = vec![];
    for one in incoming {
        let same = |old: &HeaderPreset| old.name == one.name && old.headers == one.headers;
        if presets.iter().any(same) {
            continue;
        }
        let taken = |name: &str| {
            let name = name.to_lowercase();
            presets.iter().any(|old| old.name.to_lowercase() == name)
        };
        let mut name = one.name.clone();
        let mut number = 1;
        while taken(&name) {
            number += 1;
            name = format!("{} ({number})", one.name);
        }
        let id = new_id();
        added.push(id.clone());
        presets.push(HeaderPreset {
            id,
            name,
            headers: one.headers.clone(),
        });
    }
    added
}

/// Mang mọi mẫu của một workspace sang workspace khác.
pub(crate) async fn carry(from: &Ctx, to: &Ctx) -> Result<Vec<String>, ApiError> {
    let coming = list(from.clone(), Nothing {}).await?;
    if coming.is_empty() {
        return Ok(vec![]);
    }
    change(to, move |presets| Ok(add_missing(presets, &coming))).await
}

/// Bỏ những mẫu mà [`carry`] vừa thêm.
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

/// Mẫu viết tay trong file có thể thiếu ID, hoặc chép cả ID của mẫu khác. Sửa hay xóa theo ID đó thì trúng
/// nhầm mẫu, nên đặt cho nó một ID mà lần đọc nào cũng ra như nhau.
fn name_apart(presets: &mut [HeaderPreset]) {
    let mut seen = HashSet::new();
    for (index, preset) in presets.iter_mut().enumerate() {
        if preset.id.is_empty() || !seen.insert(preset.id.clone()) {
            preset.id = format!("{index} {}", preset.name);
            seen.insert(preset.id.clone());
        }
    }
}

/// Sửa danh sách mẫu trên bản `s1post.yaml` mới nhất, giữ những gì Git vừa kéo về.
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

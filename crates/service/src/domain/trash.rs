use std::{fs, path::PathBuf};

use s1post_local::TrashEntry;
use s1post_store::{Kind, Place, Removed, StoreError};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    domain::item::{Created, Spot},
    route::{Nothing, Route},
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("trash.list", list),
        Route::new("trash.restore", restore),
        Route::new("trash.purge", purge),
        Route::new("trash.empty", empty),
    ]
}

/// Những gì cần để đưa một phần tử về chỗ cũ.
#[derive(Serialize, Deserialize)]
struct Origin {
    item: String,
    kind: Kind,
    parent: Option<String>,
    index: Option<usize>,
    path: PathBuf,
}

/// Thùng rác nằm ngoài workspace, để thứ đã xóa không bị commit lên Git.
pub(crate) fn folder(ctx: &Ctx) -> Result<PathBuf, ApiError> {
    Ok(ctx.app.data_dir().join("trash").join(&ctx.space()?.id))
}

/// Ghi nhận một phần tử vừa xóa. Trả về ID của nó trong thùng rác.
pub(crate) fn remember(ctx: &Ctx, removed: &Removed) -> Result<String, ApiError> {
    let id = s1post_store::new_id();
    let origin = Origin {
        item: removed.id.clone(),
        kind: removed.kind,
        parent: removed.place.parent.clone(),
        index: removed.place.index,
        path: removed.path.clone(),
    };
    let kind = serde_json::to_value(removed.kind)?;
    ctx.db().add_trash(
        &ctx.space()?.id,
        &id,
        kind.as_str().unwrap_or_default(),
        &removed.name,
        &serde_json::to_value(origin)?,
    )?;
    Ok(id)
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<TrashEntry>, ApiError> {
    Ok(ctx.db().trash(&ctx.space()?.id)?)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct RestoreItem {
    id: String,
    /// Bỏ trống là về chỗ cũ.
    place: Option<Spot>,
}

async fn restore(ctx: Ctx, params: RestoreItem) -> Result<Created, ApiError> {
    let (entry, origin) = find(&ctx, &params.id)?;
    let place = match params.place {
        Some(spot) => spot.into(),
        None => Place {
            parent: origin.parent.clone(),
            index: origin.index,
        },
    };
    let removed = Removed {
        id: origin.item,
        kind: origin.kind,
        name: entry.name,
        place: place.clone(),
        path: origin.path,
        detached: 0,
    };
    let id = ctx
        .files(move |files| match files.restore(&removed, &place) {
            Err(StoreError::NotFound(_)) => Err(StoreError::Refused(
                "folder chứa phần tử này không còn nữa; hãy chọn chỗ khác để đưa nó về".into(),
            )),
            result => result,
        })
        .await?;
    ctx.db().remove_trash(&params.id)?;
    ctx.emit(AppEvent::TrashChanged);
    Ok(Created { id })
}

#[derive(Deserialize, TS)]
struct PurgeItems {
    ids: Vec<String>,
}

/// Xóa hẳn, không lấy lại được.
async fn purge(ctx: Ctx, params: PurgeItems) -> Result<(), ApiError> {
    for id in &params.ids {
        discard(&ctx, id)?;
    }
    ctx.emit(AppEvent::TrashChanged);
    Ok(())
}

async fn empty(ctx: Ctx, _: Nothing) -> Result<(), ApiError> {
    for entry in ctx.db().trash(&ctx.space()?.id)? {
        discard(&ctx, &entry.id)?;
    }
    ctx.emit(AppEvent::TrashChanged);
    Ok(())
}

fn find(ctx: &Ctx, id: &str) -> Result<(TrashEntry, Origin), ApiError> {
    let entry = ctx
        .db()
        .trash_entry(&ctx.space()?.id, id)?
        .ok_or_else(|| ApiError::not_found("phần tử này không còn trong thùng rác"))?;
    let origin = serde_json::from_value(entry.origin.clone())?;
    Ok((entry, origin))
}

fn discard(ctx: &Ctx, id: &str) -> Result<(), ApiError> {
    let (_, origin) = find(ctx, id)?;
    // Mỗi lần xóa có một thư mục riêng trong thùng rác, nên bỏ cả thư mục đó.
    if let Some(dir) = origin
        .path
        .parent()
        .filter(|dir| dir.starts_with(ctx.app.data_dir()))
    {
        match fs::remove_dir_all(dir) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(ApiError::refused(format!("không xóa được: {error}")));
            }
            _ => {}
        }
    }
    Ok(ctx.db().remove_trash(id)?)
}

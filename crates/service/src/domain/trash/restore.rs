//! Đưa những thứ đã xóa về lại một workspace.

use std::{
    fs,
    path::{Path, PathBuf},
};

use s1post_local::TrashEntry;
use s1post_store::{CollectionDoc, Doc, Place, Removed, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Origin, TrashReason, announce, find, folder, forget_values, own_dir, removed};
use crate::{ApiError, ctx::Ctx, domain::item::Spot, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![Route::new("trash.restore", restore)]
}

#[derive(Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
struct RestoreItem {
    id: String,
    /// Bỏ trống là về chỗ cũ.
    place: Option<Spot>,
    /// Tạo một collection tên này ở nơi nhận rồi đặt vào đó, thay cho `place`.
    new_collection: Option<String>,
    /// Thư mục của workspace nhận. Bỏ trống là workspace cũ.
    workspace: Option<String>,
}

#[derive(Serialize, TS)]
struct Restored {
    id: String,
    /// ID của cấp trực tiếp chứa nó.
    parent: Option<String>,
    /// ID của workspace đang chứa nó.
    workspace: String,
    /// Tên các biến bí mật có giá trị không đi theo sang workspace khác.
    left: Vec<String>,
}

/// Đưa một thứ về chỗ cũ trong workspace mà nó bị xóa từ đó.
pub(crate) async fn bring_back(ctx: &Ctx, id: &str) -> Result<(), ApiError> {
    let params = RestoreItem {
        id: id.to_owned(),
        ..RestoreItem::default()
    };
    restore(ctx.clone(), params).await.map(drop)
}

async fn restore(ctx: Ctx, params: RestoreItem) -> Result<Restored, ApiError> {
    let (entry, origin) = find(&ctx.app, &params.id)?;
    let target = match params.workspace {
        Some(path) => ctx.at(Some(path)).await?,
        None => home(&ctx, &entry, &origin).await?,
    };
    let workspace = target.space()?.id.clone();
    let removed = removed(&entry, &origin);
    let place = match params.place {
        Some(spot) => spot.into(),
        None if workspace == entry.workspace => removed.place.clone(),
        // Chỗ cũ chỉ có nghĩa trong workspace cũ.
        None => Place::default(),
    };
    let made = params.new_collection;
    let bin = folder(&target)?.join("dang-dua-ve");
    // Thứ đã hết quyền xem vẫn còn trên server dưới ID cũ, nên đưa về thì là phần tử mới.
    let renew = origin.reason == Some(TrashReason::Unseen);
    let (id, parent) = target
        .files(move |files| {
            let id = match made {
                Some(name) => restore_into_new(files, &removed, name, &bin)?,
                None => match files.restore(&removed, &place) {
                    Err(StoreError::NotFound(_)) => {
                        return Err(StoreError::Refused(
                            "this item's old location is gone; choose another place to restore it to"
                                .into(),
                        ));
                    }
                    result => result?,
                },
            };
            let id = if renew {
                with_new_ids(files, &id, &bin)?
            } else {
                id
            };
            let parent = files.get(&id)?.parent.clone();
            Ok((id, parent))
        })
        .await?;
    let left = if workspace == entry.workspace {
        vec![]
    } else {
        carry_values(&ctx, &entry, &origin, (&workspace, &id))?
    };
    if let Some(dir) = own_dir(&ctx.app, &origin) {
        let _ = fs::remove_dir_all(dir);
    }
    ctx.db().remove_trash(&params.id)?;
    if workspace != entry.workspace {
        forget_values(&ctx.app, &entry, &origin)?;
    }
    announce(&ctx.app);
    Ok(Restored {
        id,
        parent,
        workspace,
        left,
    })
}

fn with_new_ids(files: &mut Workspace, id: &str, bin: &Path) -> Result<String, StoreError> {
    let name = files.get(id)?.doc.name().to_owned();
    // File hỏng bên trong không chép theo được, nên bản cũ ở lại chỗ cất tạm.
    let is_whole = is_readable(files, id)?;
    let copy = files.duplicate(id, &name)?;
    let removed = files.remove(id, bin)?;
    if is_whole {
        let _ = removed.path.parent().map(fs::remove_dir_all);
    }
    Ok(copy)
}

fn is_readable(files: &Workspace, id: &str) -> Result<bool, StoreError> {
    let entry = files.get(id)?;
    let mut inside = entry.children.iter().map(|child| is_readable(files, child));
    Ok(entry.problem.is_none()
        && inside.try_fold(true, |all, one| Ok::<_, StoreError>(all && one?))?)
}

fn restore_into_new(
    files: &mut Workspace,
    removed: &Removed,
    name: String,
    bin: &Path,
) -> Result<String, StoreError> {
    let doc = Doc::Collection(CollectionDoc {
        name,
        ..CollectionDoc::default()
    });
    let parent = files.add(doc, &Place::default())?;
    let place = Place {
        parent: Some(parent.clone()),
        index: None,
    };
    files.restore(removed, &place).inspect_err(|_| {
        let _ = files.remove(&parent, bin);
        let _ = fs::remove_dir_all(bin);
    })
}

/// Giá trị riêng của máy này đi theo sang workspace khác, trừ giá trị bí mật. Trả về tên những bí
/// mật bị để lại.
fn carry_values(
    ctx: &Ctx,
    entry: &TrashEntry,
    origin: &Origin,
    (workspace, id): (&str, &str),
) -> Result<Vec<String>, ApiError> {
    for (name, value) in ctx.db().local_values(&entry.workspace, &origin.item)? {
        ctx.db()
            .set_local_value(workspace, id, &name, value.as_ref())?;
    }
    let owner = crate::values::secret_owner(&entry.workspace, &origin.item);
    let saved = ctx.db().secrets(&owner)?;
    Ok(saved.into_iter().map(|row| row.name).collect())
}

/// Workspace mà phần tử bị xóa từ đó.
async fn home(ctx: &Ctx, entry: &TrashEntry, origin: &Origin) -> Result<Ctx, ApiError> {
    if ctx
        .space
        .as_ref()
        .is_some_and(|space| space.id == entry.workspace)
    {
        return Ok(ctx.clone());
    }
    let known = ctx.db().workspace(&entry.workspace)?;
    let last = known.map(|known| PathBuf::from(known.path));
    for path in [last, origin.workspace_path.clone()].into_iter().flatten() {
        if Workspace::is_workspace(&path) {
            let there = ctx.at(Some(path.display().to_string())).await?;
            if there.space()?.id == entry.workspace {
                return Ok(there);
            }
        }
    }
    Err(ApiError::refused(
        "the old workspace directory is gone; choose another workspace to restore into",
    ))
}

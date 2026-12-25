//! Đọc và sửa từng phần tử của cây.

use s1post_store::{
    AuthDoc, Doc, Entry, Field, Kind, Place, Placed, Removed, Scripts, SendSettings, StoreError,
    Tree, Workspace,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, AppEvent, ctx::Ctx, domain::trash, route::Route};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("item.read", read),
        Route::new("item.lineage", lineage),
        Route::new("item.save", save),
        Route::new("item.create", create),
        Route::new("item.rename", rename),
        Route::new("item.move", relocate),
        Route::new("item.putBack", put_back),
        Route::new("item.link", link),
        Route::new("item.relink", relink),
        Route::new("item.duplicate", duplicate),
        Route::new("item.remove", remove),
        Route::new("item.tree", tree),
        Route::new("item.insert", insert),
    ]
}

#[derive(Deserialize, TS)]
struct ItemId {
    id: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ItemView {
    id: String,
    kind: Kind,
    doc: Doc,
    /// Gửi lại khi lưu, để biết file có bị sửa từ bên ngoài không.
    revision: String,
    path: String,
    /// ID các cấp chứa phần tử, collection đứng đầu.
    ancestors: Vec<String>,
}

async fn read(ctx: Ctx, params: ItemId) -> Result<ItemView, ApiError> {
    ctx.files(move |files| {
        let entry = files.get(&params.id)?;
        if let Some(problem) = &entry.problem {
            return Err(StoreError::Broken(problem.message.clone()));
        }
        let mut ancestors: Vec<String> = files
            .lineage(&params.id)
            .iter()
            .skip(1)
            .map(|entry| entry.id.clone())
            .collect();
        ancestors.reverse();
        Ok(ItemView {
            id: entry.id.clone(),
            kind: entry.kind,
            doc: entry.doc.as_ref().clone(),
            revision: entry.revision.clone(),
            path: entry.path.display().to_string(),
            ancestors,
        })
    })
    .await
}

/// Một cấp chứa request, và những gì request được hưởng từ cấp đó.
#[derive(Serialize, TS)]
struct ParentLevel {
    id: String,
    kind: Kind,
    name: String,
    headers: Vec<Field>,
    auth: Option<AuthDoc>,
    scripts: Scripts,
    settings: SendSettings,
}

/// Từ chính folder hoặc collection này lên tới collection ngoài cùng.
async fn lineage(ctx: Ctx, params: ItemId) -> Result<Vec<ParentLevel>, ApiError> {
    ctx.files(move |files| {
        files.get(&params.id)?;
        let line = files.lineage(&params.id);
        Ok(line.iter().filter_map(|entry| level(entry)).collect())
    })
    .await
}

fn level(entry: &Entry) -> Option<ParentLevel> {
    let (headers, auth, scripts, settings) = match entry.doc.as_ref() {
        Doc::Collection(doc) => (&doc.headers, &doc.auth, &doc.scripts, &doc.settings),
        Doc::Folder(doc) => (&doc.headers, &doc.auth, &doc.scripts, &doc.settings),
        Doc::Request(_) | Doc::Environment(_) => return None,
    };
    Some(ParentLevel {
        id: entry.id.clone(),
        kind: entry.kind,
        name: entry.doc.name().to_owned(),
        headers: headers.clone(),
        auth: auth.clone(),
        scripts: scripts.clone(),
        settings: settings.clone(),
    })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SaveItem {
    id: String,
    doc: Doc,
    /// Bản đang sửa. Bỏ trống là ghi đè dù file đã đổi.
    revision: Option<String>,
}

#[derive(Serialize, TS)]
struct Saved {
    revision: String,
}

async fn save(ctx: Ctx, params: SaveItem) -> Result<Saved, ApiError> {
    ctx.files(move |files| {
        if params.revision.is_none() {
            files.reload()?;
        }
        let revision = files.save(&params.id, params.doc, params.revision.as_deref())?;
        Ok(Saved { revision })
    })
    .await
}

/// Chỗ đặt phần tử. Thiếu `index` là cuối danh sách, thiếu `parent` là cấp ngoài cùng.
#[derive(Clone, Default, Deserialize, TS)]
#[serde(default)]
#[ts(optional_fields)]
pub(crate) struct Spot {
    pub parent: Option<String>,
    pub index: Option<usize>,
}

impl From<Spot> for Place {
    fn from(spot: Spot) -> Self {
        Self {
            parent: spot.parent,
            index: spot.index,
        }
    }
}

#[derive(Deserialize, TS)]
struct CreateItem {
    doc: Doc,
    place: Spot,
}

#[derive(Serialize, TS)]
pub(crate) struct Created {
    pub id: String,
}

async fn create(ctx: Ctx, params: CreateItem) -> Result<Created, ApiError> {
    ctx.files(move |files| {
        let id = files.add(params.doc, &params.place.into())?;
        Ok(Created { id })
    })
    .await
}

#[derive(Deserialize, TS)]
struct RenameItem {
    id: String,
    name: String,
}

async fn rename(ctx: Ctx, params: RenameItem) -> Result<Saved, ApiError> {
    ctx.files(move |files| {
        let mut doc = files.get(&params.id)?.doc.as_ref().clone();
        doc.set_name(params.name.trim());
        let revision = files.save(&params.id, doc, None)?;
        Ok(Saved { revision })
    })
    .await
}

#[derive(Deserialize, TS)]
struct MoveItems {
    ids: Vec<String>,
    place: Spot,
}

#[derive(Serialize, TS)]
struct Moved {
    /// Chỗ cũ của mọi phần tử đã đổi chỗ, để hoàn tác bằng `item.putBack`.
    undo: Vec<Placed>,
}

async fn relocate(ctx: Ctx, params: MoveItems) -> Result<Moved, ApiError> {
    ctx.files(move |files| {
        let undo = files.relocate(&params.ids, &params.place.into())?;
        Ok(Moved { undo })
    })
    .await
}

#[derive(Deserialize, TS)]
struct PutBack {
    places: Vec<Placed>,
}

async fn put_back(ctx: Ctx, params: PutBack) -> Result<(), ApiError> {
    ctx.files(move |files| files.put_back(&params.places)).await
}

#[derive(Serialize, TS)]
struct CreatedItems {
    ids: Vec<String>,
}

/// Thêm bản liên kết của các phần tử này: mỗi request mới đi theo request gốc của nó.
async fn link(ctx: Ctx, params: MoveItems) -> Result<CreatedItems, ApiError> {
    ctx.files(move |files| {
        let mut place: Place = params.place.into();
        let mut ids = vec![];
        for id in &params.ids {
            let copy = files.tree(id)?.as_links();
            ids.push(files.insert(&copy, &place)?);
            place.index = place.index.map(|index| index + 1);
        }
        Ok(CreatedItems { ids })
    })
    .await
}

#[derive(Deserialize, TS)]
struct Relink {
    id: String,
    /// Request sẽ làm bản gốc.
    to: String,
}

async fn relink(ctx: Ctx, params: Relink) -> Result<(), ApiError> {
    ctx.files(move |files| files.relink(&params.id, &params.to))
        .await
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct DuplicateItem {
    id: String,
    name: Option<String>,
}

async fn duplicate(ctx: Ctx, params: DuplicateItem) -> Result<Created, ApiError> {
    ctx.files(move |files| {
        let name = match params.name {
            Some(name) => name,
            None => copy_name(files, &params.id)?,
        };
        let id = files.duplicate(&params.id, &name)?;
        Ok(Created { id })
    })
    .await
}

/// "Tạo đơn (bản sao)", rồi "Tạo đơn (bản sao 2)".
fn copy_name(files: &Workspace, id: &str) -> Result<String, StoreError> {
    let entry = files.get(id)?;
    let name = entry.doc.name();
    let siblings = match &entry.parent {
        Some(parent) => files.get(parent)?.children.as_slice(),
        None if entry.kind == Kind::Environment => files.environments(),
        None => files.collections(),
    };
    let taken = |name: &str| {
        let mut others = siblings.iter().filter_map(|id| files.get(id).ok());
        others.any(|entry| entry.doc.name() == name)
    };
    let first = format!("{name} (bản sao)");
    if !taken(&first) {
        return Ok(first);
    }
    Ok((2..)
        .map(|number| format!("{name} (bản sao {number})"))
        .find(|name| !taken(name))
        .unwrap_or(first))
}

#[derive(Deserialize, TS)]
struct RemoveItems {
    ids: Vec<String>,
}

#[derive(Serialize, TS)]
struct RemovedItems {
    /// ID trong thùng rác, để hoàn tác.
    trash: Vec<String>,
    /// Số bản liên kết ở nơi khác đã được tách ra thành request riêng.
    detached: usize,
}

async fn remove(ctx: Ctx, params: RemoveItems) -> Result<RemovedItems, ApiError> {
    let folder = trash::folder(&ctx)?;
    let (removed, failure): (Vec<Removed>, _) = ctx
        .files(move |files| {
            let mut removed = vec![];
            for id in &params.ids {
                match files.remove(id, &folder) {
                    Ok(item) => removed.push(item),
                    // Phần tử nằm trong một folder vừa bị xóa thì đã đi cùng folder đó.
                    Err(StoreError::NotFound(_)) if !removed.is_empty() => {}
                    Err(error) => return Ok((removed, Some(error))),
                }
            }
            Ok((removed, None))
        })
        .await?;
    // Hỏng giữa chừng thì những gì đã xóa vẫn phải nằm trong thùng rác để lấy lại được.
    let trash = removed
        .iter()
        .map(|item| trash::remember(&ctx, item))
        .collect::<Result<_, _>>()?;
    ctx.emit(AppEvent::TrashChanged);
    match failure {
        Some(error) => Err(error.into()),
        None => Ok(RemovedItems {
            trash,
            detached: removed.iter().map(|item| item.detached).sum(),
        }),
    }
}

/// Một phần tử cùng mọi thứ bên trong.
#[derive(Clone, Serialize, Deserialize, TS)]
pub(crate) struct ItemTree {
    pub id: String,
    pub doc: Doc,
    #[serde(default)]
    pub children: Vec<ItemTree>,
}

impl From<&Tree> for ItemTree {
    fn from(tree: &Tree) -> Self {
        Self {
            id: tree.id.clone(),
            doc: tree.doc.as_ref().clone(),
            children: tree.children.iter().map(Self::from).collect(),
        }
    }
}

impl From<ItemTree> for Tree {
    fn from(tree: ItemTree) -> Self {
        Self {
            id: tree.id,
            doc: tree.doc.into(),
            children: tree.children.into_iter().map(Self::from).collect(),
        }
    }
}

async fn tree(ctx: Ctx, params: ItemId) -> Result<ItemTree, ApiError> {
    ctx.files(move |files| Ok(ItemTree::from(&files.tree(&params.id)?)))
        .await
}

#[derive(Deserialize, TS)]
struct InsertTree {
    tree: ItemTree,
    place: Spot,
}

/// Thêm cả một cây, dùng khi dán hoặc nhập.
async fn insert(ctx: Ctx, params: InsertTree) -> Result<Created, ApiError> {
    ctx.files(move |files| {
        let id = files.insert(&params.tree.into(), &params.place.into())?;
        Ok(Created { id })
    })
    .await
}

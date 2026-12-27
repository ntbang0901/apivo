//! Đọc và sửa từng phần tử của cây.

mod carry;
mod left;
mod survey;
mod transfer;

pub(crate) use transfer::{move_whole, take_back};

use std::collections::BTreeMap;

use s1post_store::{
    AuthDoc, CheckDoc, Doc, Entry, Field, Kind, Place, Placed, Scripts, SendSettings, StoreError,
    Tree, Workspace,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    domain::{cookies, rename::EditedDoc, trash, vault},
    route::Route,
};
use carry::Brought;
use transfer::{LeftVariables, carry_values};

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = vec![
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
    ];
    routes.extend(survey::routes());
    routes.extend(transfer::routes());
    routes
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
    checks: Vec<CheckDoc>,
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
    let (headers, auth, scripts, checks, settings) = match entry.doc.as_ref() {
        Doc::Collection(doc) => (
            &doc.headers,
            &doc.auth,
            &doc.scripts,
            &doc.checks,
            &doc.settings,
        ),
        Doc::Folder(doc) => (
            &doc.headers,
            &doc.auth,
            &doc.scripts,
            &doc.checks,
            &doc.settings,
        ),
        Doc::Request(_)
        | Doc::Environment(_)
        | Doc::Dataset(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Mock(_) => return None,
    };
    Some(ParentLevel {
        id: entry.id.clone(),
        kind: entry.kind,
        name: entry.doc.name().to_owned(),
        headers: headers.clone(),
        auth: auth.clone(),
        scripts: scripts.clone(),
        checks: checks.clone(),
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
    let new = scripts_of(&params.doc).cloned();
    let (revision, root, old) = ctx
        .files(move |files| {
            if params.revision.is_none() {
                files.reload()?;
            }
            let line = files.lineage(&params.id);
            let root = line.last().map(|entry| entry.id.clone());
            let old = line
                .first()
                .and_then(|entry| scripts_of(&entry.doc).cloned());
            let revision = files.save(&params.id, params.doc, params.revision.as_deref())?;
            Ok((revision, root, old))
        })
        .await?;
    if let (Some(root), Some(new)) = (root, new) {
        vault::follow_edit(&ctx, &root, old.as_ref(), &new)?;
        cookies::follow_edit(&ctx, &root, old.as_ref(), &new)?;
    }
    Ok(Saved { revision })
}

fn scripts_of(doc: &Doc) -> Option<&Scripts> {
    match doc {
        Doc::Collection(doc) => Some(&doc.scripts),
        Doc::Folder(doc) => Some(&doc.scripts),
        Doc::Request(doc) => Some(&doc.scripts),
        Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => None,
        Doc::WebSocket(_) | Doc::Grpc(_) => None,
    }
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

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct Relocate {
    ids: Vec<String>,
    place: Spot,
    /// Chép theo những biến của collection cũ mà chỗ mới chưa có.
    bring: Option<bool>,
}

#[derive(Serialize, TS)]
struct Moved {
    /// Chỗ cũ của mọi phần tử đã đổi chỗ, để hoàn tác bằng `item.putBack`.
    undo: Vec<Placed>,
    brought: Option<Brought>,
}

async fn relocate(ctx: Ctx, params: Relocate) -> Result<Moved, ApiError> {
    let Relocate { ids, place, bring } = params;
    let into = place.parent.clone().filter(|_| bring == Some(true));
    let mut left = None;
    if let Some(into) = into {
        // Phải tính trước khi chuyển, vì sau đó không còn biết chúng từ đâu tới.
        let used = left::used_by(&ctx, ids.clone()).await?;
        left = Some(left::missing_in(&ctx, &into, used).await?);
    }
    let undo = ctx
        .files(move |files| files.relocate(&ids, &place.into()))
        .await?;
    let brought = match left {
        Some((scope, left)) if !left.is_empty() => {
            match carry::bring(&ctx, scope, left).await {
                Ok(brought) => Some(brought),
                // Không chép được biến thì coi như chưa chuyển, vì request sẽ hỏng ở chỗ mới.
                Err(error) => {
                    ctx.files(move |files| files.put_back(&undo)).await?;
                    return Err(error);
                }
            }
        }
        _ => None,
    };
    Ok(Moved { undo, brought })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct PutBack {
    places: Vec<Placed>,
    brought: Option<Brought>,
}

async fn put_back(ctx: Ctx, params: PutBack) -> Result<(), ApiError> {
    let is_back = ctx
        .files(move |files| {
            files.put_back(&params.places)?;
            let mut places = params.places.iter();
            Ok(!places.any(|place| files.is_away_from(place)))
        })
        .await?;
    if !is_back {
        // Biến đã chép theo cũng ở lại, vì request còn cần chúng ở đây.
        return Err(ApiError::refused(
            "chỗ cũ không còn nữa, nên phần tử vẫn nằm ở chỗ mới",
        ));
    }
    match params.brought {
        Some(brought) => carry::take_out(&ctx, brought).await,
        None => Ok(()),
    }
}

#[derive(Serialize, TS)]
struct CreatedItems {
    ids: Vec<String>,
}

/// Thêm bản liên kết của các phần tử này: mỗi request mới đi theo request gốc của nó.
async fn link(ctx: Ctx, params: MoveItems) -> Result<CreatedItems, ApiError> {
    ctx.files(move |files| {
        let ids = params.ids.iter();
        let copies: Result<Vec<Tree>, StoreError> = ids
            .map(|id| files.tree(id).map(|tree| tree.as_links()))
            .collect();
        let ids = files.insert_all(&copies?, &params.place.into())?;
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
    /// Những bản đang sửa: bản sao lấy đúng chữ người dùng đang thấy thay cho chữ trong file.
    drafts: Option<Vec<EditedDoc>>,
}

#[derive(Serialize, TS)]
struct Duplicated {
    id: String,
    /// Những bí mật mà bản sao chưa có giá trị.
    secrets: Vec<LeftVariables>,
}

async fn duplicate(ctx: Ctx, params: DuplicateItem) -> Result<Duplicated, ApiError> {
    let old = params.id.clone();
    let id = ctx
        .files(move |files| {
            let drafts = params.drafts.into_iter().flatten();
            let edited: BTreeMap<_, _> = drafts.map(|draft| (draft.id, draft.doc)).collect();
            let name = match params.name {
                Some(name) => name,
                None => copy_name(files, &params.id, edited.get(&params.id).map(Doc::name))?,
            };
            let copy = files.duplicate_edited(&params.id, &name, &edited)?;
            super::mock::detach_copy(files, &copy)?;
            Ok(copy)
        })
        .await?;
    let secrets = carry_values(&ctx, &ctx, &[(old, id.clone())]).await?;
    Ok(Duplicated { id, secrets })
}

/// "Tạo đơn (bản sao)", rồi "Tạo đơn (bản sao 2)".
pub(crate) fn copy_name(
    files: &Workspace,
    id: &str,
    typed: Option<&str>,
) -> Result<String, StoreError> {
    let entry = files.get(id)?;
    let name = typed.unwrap_or_else(|| entry.doc.name());
    let siblings = match &entry.parent {
        Some(parent) => files.get(parent)?.children.as_slice(),
        None if entry.kind == Kind::Environment => files.environments(),
        None if entry.kind == Kind::Dataset => files.datasets(),
        None if entry.kind == Kind::Mock => files.mocks(),
        None => files.collections(),
    };
    let taken = |name: &str| {
        let mut others = siblings.iter().filter_map(|id| files.get(id).ok());
        others.any(|entry| entry.doc.name() == name)
    };
    // Bản gốc chưa đặt tên thì không để dấu cách đứng đầu.
    let first = format!("{name} (bản sao)").trim_start().to_owned();
    if !taken(&first) {
        return Ok(first);
    }
    Ok((2..)
        .map(|number| format!("{name} (bản sao {number})").trim_start().to_owned())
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
    let (thrown, failure) = ctx
        .files(move |files| Ok(trash::throw(files, &params.ids, &folder)))
        .await?;
    // Hỏng giữa chừng thì những gì đã xóa vẫn phải nằm trong thùng rác để lấy lại được.
    let trash = trash::remember(&ctx, &thrown)?;
    match failure {
        Some(error) => Err(error.into()),
        None => Ok(RemovedItems {
            trash,
            detached: thrown.iter().map(|one| one.removed.detached).sum(),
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

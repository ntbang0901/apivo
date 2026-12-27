//! Thùng rác của mọi workspace trên máy này.

mod restore;

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
};

use s1post_local::{TrashEntry, now};
use s1post_store::{Doc, Kind, Place, Removed, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError, App, AppEvent,
    ctx::Ctx,
    domain::{monitor, workspace::TreeNode},
    route::{Nothing, Route},
};

pub(crate) use restore::bring_back;

pub(crate) const DAY: i64 = 24 * 60 * 60 * 1000;

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = vec![
        Route::new("trash.list", list),
        Route::new("trash.peek", peek),
        Route::new("trash.read", read),
        Route::new("trash.purge", purge),
    ];
    routes.extend(restore::routes());
    routes
}

/// Những gì cần để đưa một phần tử về chỗ cũ, và để nói cho người dùng biết nó từng ở đâu.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Origin {
    item: String,
    kind: Kind,
    parent: Option<String>,
    index: Option<usize>,
    path: PathBuf,
    /// Chỉ có ở request.
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    trail: Vec<String>,
    #[serde(default)]
    inside: usize,
    #[serde(default)]
    workspace_name: String,
    #[serde(default)]
    workspace_path: Option<PathBuf>,
    /// Trống là người dùng tự xóa ở máy này.
    #[serde(default)]
    reason: Option<TrashReason>,
}

/// Vì sao đồng bộ cất một thứ đi.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "why", rename_all = "camelCase")]
pub(crate) enum TrashReason {
    /// Đã bị xóa trên server. `by` trống khi không biết ai.
    Remote { by: String },
    /// Không còn quyền xem.
    Unseen,
}

/// Một phần tử vừa rời khỏi cây mà thùng rác chưa ghi nhận.
pub(crate) struct Thrown {
    pub removed: Removed,
    origin: Origin,
}

/// Chuyển các phần tử vào `folder`. Hỏng giữa chừng thì trả về cả những gì đã chuyển lẫn lỗi.
pub(crate) fn throw(
    files: &mut Workspace,
    ids: &[String],
    folder: &std::path::Path,
) -> (Vec<Thrown>, Option<StoreError>) {
    let mut thrown = vec![];
    for id in ids {
        let trail = trail(files, id);
        let inside = count(files, id);
        let method = match files.get(id).map(|entry| entry.doc.as_ref()) {
            Ok(Doc::Request(doc)) => Some(doc.method.clone()),
            _ => None,
        };
        match files.remove(id, folder) {
            Ok(removed) => thrown.push(Thrown {
                origin: Origin {
                    item: removed.id.clone(),
                    kind: removed.kind,
                    parent: removed.place.parent.clone(),
                    index: removed.place.index,
                    path: removed.path.clone(),
                    method,
                    trail,
                    inside,
                    workspace_name: files.manifest().name.clone(),
                    workspace_path: Some(files.root().to_owned()),
                    reason: None,
                },
                removed,
            }),
            // Phần tử nằm trong một folder vừa bị xóa thì đã đi cùng folder đó.
            Err(StoreError::NotFound(_)) if !thrown.is_empty() => {}
            Err(error) => return (thrown, Some(error)),
        }
    }
    (thrown, None)
}

/// [`throw`] cho thứ mà đồng bộ cất đi chứ không phải người dùng.
pub(crate) fn throw_away(
    files: &mut Workspace,
    id: &str,
    folder: &std::path::Path,
    reason: &TrashReason,
) -> (Vec<Thrown>, Option<StoreError>) {
    let (mut thrown, error) = throw(files, &[id.to_owned()], folder);
    for one in &mut thrown {
        one.origin.reason = Some(reason.clone());
    }
    (thrown, error)
}

/// ID của mọi phần tử mà chính app đã xóa khỏi workspace này, kể cả những thứ nằm bên trong.
pub(crate) fn removed_here(app: &App, workspace: &str) -> Result<HashSet<String>, ApiError> {
    let mut ids = HashSet::new();
    for entry in app.db().trash()? {
        let origin: Origin = serde_json::from_value(entry.origin.clone())?;
        if entry.workspace != workspace || origin.reason.is_some() {
            continue;
        }
        ids.extend(ids_in(&entry, &origin));
    }
    Ok(ids)
}

/// ID của phần tử đã xóa và mọi thứ nằm trong nó.
fn ids_in(entry: &TrashEntry, origin: &Origin) -> Vec<String> {
    let mut ids = vec![origin.item.clone()];
    if origin.inside > 0 {
        let inside = Workspace::peek(&removed(entry, origin));
        ids.extend(
            inside
                .iter()
                .flat_map(|files| files.entries().map(|one| one.id.clone())),
        );
    }
    ids
}

/// Tên các cấp chứa phần tử, collection đứng đầu.
fn trail(files: &Workspace, id: &str) -> Vec<String> {
    let line = files.lineage(id);
    let above = line.iter().skip(1).rev();
    above.map(|entry| entry.doc.name().to_owned()).collect()
}

fn count(files: &Workspace, id: &str) -> usize {
    let mut waiting = vec![id];
    let mut count = 0;
    while let Some(id) = waiting.pop() {
        if let Ok(entry) = files.get(id) {
            count += entry.children.len();
            waiting.extend(entry.children.iter().map(String::as_str));
        }
    }
    count
}

/// Thùng rác nằm ngoài workspace, để thứ đã xóa không bị commit lên Git.
pub(crate) fn folder(ctx: &Ctx) -> Result<PathBuf, ApiError> {
    Ok(ctx.app.data_dir().join("trash").join(&ctx.space()?.id))
}

/// Ghi nhận những phần tử vừa xóa. Trả về ID của chúng trong thùng rác.
pub(crate) fn remember(ctx: &Ctx, thrown: &[Thrown]) -> Result<Vec<String>, ApiError> {
    let ids = record(ctx, thrown)?;
    announce(&ctx.app);
    Ok(ids)
}

/// Như [`remember`], nhưng người gọi còn xóa tiếp và tự báo cho các cửa sổ khi xong.
pub(crate) fn record(ctx: &Ctx, thrown: &[Thrown]) -> Result<Vec<String>, ApiError> {
    let mut ids = vec![];
    for one in thrown {
        let id = s1post_store::new_id();
        let kind = serde_json::to_value(one.origin.kind)?;
        ctx.db().add_trash(&TrashEntry {
            id: id.clone(),
            workspace: ctx.space()?.id.clone(),
            removed_at: now(),
            kind: kind.as_str().unwrap_or_default().to_owned(),
            name: one.removed.name.clone(),
            origin: serde_json::to_value(&one.origin)?,
        })?;
        ids.push(id);
    }
    Ok(ids)
}

/// Thùng rác là chung, nên mọi cửa sổ đều phải biết.
pub(crate) fn announce(app: &App) {
    app.emit(None, AppEvent::TrashChanged);
}

/// Một thứ đã xóa.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct TrashItem {
    id: String,
    /// ID của phần tử lúc còn trong cây.
    item: String,
    kind: Kind,
    name: String,
    /// Chỉ có ở request.
    method: Option<String>,
    removed_at: i64,
    /// Lúc tự xóa hẳn. `null` khi được giữ mãi.
    expires_at: Option<i64>,
    /// Số phần tử nằm bên trong.
    inside: usize,
    /// Tên các cấp từng chứa nó, collection đứng đầu.
    trail: Vec<String>,
    /// ID của cấp trực tiếp chứa nó.
    parent: Option<String>,
    workspace: String,
    workspace_name: String,
    /// `null` khi không còn thấy thư mục của workspace đó.
    workspace_path: Option<String>,
    /// `null` khi người dùng tự xóa ở máy này.
    reason: Option<TrashReason>,
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<TrashItem>, ApiError> {
    let days = i64::from(ctx.app.settings().trash_days);
    let workspaces = ctx.db().workspaces()?;
    let mut paths: HashMap<String, Option<PathBuf>> = HashMap::new();
    let mut items = vec![];
    for entry in ctx.db().trash()? {
        let origin: Origin = serde_json::from_value(entry.origin)?;
        let known = workspaces.iter().find(|known| known.id == entry.workspace);
        let path = paths.entry(entry.workspace.clone()).or_insert_with(|| {
            // Workspace có thể đã được dời đi, nên chỗ mở gần nhất đáng tin hơn chỗ lúc xóa.
            let last = known.map(|known| PathBuf::from(&known.path));
            let places = [last, origin.workspace_path.clone()];
            let mut places = places.into_iter().flatten();
            places.find(|path| Workspace::is_workspace(path))
        });
        items.push(TrashItem {
            id: entry.id,
            item: origin.item,
            kind: origin.kind,
            name: entry.name,
            method: origin.method,
            removed_at: entry.removed_at,
            expires_at: (days > 0).then(|| entry.removed_at + days * DAY),
            inside: origin.inside,
            trail: origin.trail,
            parent: origin.parent,
            workspace: entry.workspace,
            workspace_name: known.map_or(origin.workspace_name, |known| known.name.clone()),
            workspace_path: path.as_ref().map(|path| path.display().to_string()),
            reason: origin.reason,
        });
    }
    Ok(items)
}

#[derive(Deserialize, TS)]
struct TrashId {
    id: String,
}

/// Những gì nằm trong một thứ đã xóa, để xem trước khi đưa về.
#[derive(Serialize, TS)]
struct TrashContent {
    /// ID của phần tử ngoài cùng.
    root: String,
    nodes: Vec<TreeNode>,
}

async fn peek(ctx: Ctx, params: TrashId) -> Result<TrashContent, ApiError> {
    look(&ctx, &params.id, |files| {
        let root = files.collections().first().cloned().unwrap_or_default();
        let mut nodes = vec![];
        let mut waiting = vec![root.clone()];
        while let Some(id) = waiting.pop() {
            let entry = files.get(&id)?;
            waiting.extend(entry.children.iter().rev().cloned());
            nodes.push(TreeNode::of(entry));
        }
        Ok(TrashContent { root, nodes })
    })
    .await
}

#[derive(Deserialize, TS)]
struct ReadTrash {
    id: String,
    /// Phần tử nằm trong đó.
    item: String,
}

async fn read(ctx: Ctx, params: ReadTrash) -> Result<Doc, ApiError> {
    look(&ctx, &params.id, move |files| {
        let entry = files.get(&params.item)?;
        match &entry.problem {
            Some(problem) => Err(StoreError::Broken(problem.message.clone())),
            None => Ok(entry.doc.as_ref().clone()),
        }
    })
    .await
}

async fn look<T: Send + 'static>(
    ctx: &Ctx,
    id: &str,
    work: impl FnOnce(&Workspace) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, ApiError> {
    let (entry, origin) = find(&ctx.app, id)?;
    let removed = removed(&entry, &origin);
    let done = tokio::task::spawn_blocking(move || work(&Workspace::peek(&removed)?)).await?;
    Ok(done?)
}

fn removed(entry: &TrashEntry, origin: &Origin) -> Removed {
    Removed {
        id: origin.item.clone(),
        kind: origin.kind,
        name: entry.name.clone(),
        place: Place {
            parent: origin.parent.clone(),
            index: origin.index,
        },
        path: origin.path.clone(),
        detached: 0,
    }
}

#[derive(Deserialize, TS)]
struct PurgeItems {
    ids: Vec<String>,
}

/// Xóa hẳn, không lấy lại được.
async fn purge(ctx: Ctx, params: PurgeItems) -> Result<(), ApiError> {
    let app = ctx.app.clone();
    let done = tokio::task::spawn_blocking(move || {
        let result = params.ids.iter().try_for_each(|id| discard(&app, id));
        announce(&app);
        result
    });
    done.await?
}

/// Xóa hẳn những thứ đã quá số ngày người dùng chọn. Cái nào chưa xóa được thì để lần sau.
pub(crate) fn sweep(app: &App) {
    let days = i64::from(app.settings().trash_days);
    if days == 0 {
        return;
    }
    let app = app.clone();
    tokio::task::spawn_blocking(move || {
        let oldest = now() - days * DAY;
        // Monitor đã xóa theo cùng hạn với thùng rác.
        let _ = monitor::purge(&app, oldest);
        let entries = app.db().trash().unwrap_or_default();
        let old = entries.iter().filter(|entry| entry.removed_at < oldest);
        let gone = old.filter(|entry| discard(&app, &entry.id).is_ok()).count();
        if gone > 0 {
            announce(&app);
        }
    });
}

fn find(app: &App, id: &str) -> Result<(TrashEntry, Origin), ApiError> {
    let entry = app
        .db()
        .trash_entry(id)?
        .ok_or_else(|| ApiError::not_found("phần tử này không còn trong thùng rác"))?;
    let origin = serde_json::from_value(entry.origin.clone())?;
    Ok((entry, origin))
}

/// Mỗi lần xóa có một thư mục riêng trong thùng rác.
fn own_dir(app: &App, origin: &Origin) -> Option<PathBuf> {
    let trash = app.data_dir().join("trash");
    let dir = origin.path.parent()?;
    let is_own =
        dir.starts_with(&trash) && dir.components().count() > trash.components().count() + 1;
    is_own.then(|| dir.to_owned())
}

fn discard(app: &App, id: &str) -> Result<(), ApiError> {
    let (entry, origin) = find(app, id)?;
    // Đồng bộ còn chưa gửi lệnh xóa thì phải nhớ đây là người dùng tự xóa, sau khi dấu ở đây mất.
    if origin.reason.is_none() {
        app.sync().purged(&entry.workspace, ids_in(&entry, &origin));
    }
    if let Some(dir) = own_dir(app, &origin) {
        match fs::remove_dir_all(dir) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(ApiError::refused(format!("không xóa được: {error}")));
            }
            _ => {}
        }
    }
    app.db().remove_trash(id)?;
    forget_values(app, &entry, &origin)
}

/// Xóa hẳn một nơi giữ biến thì giá trị riêng và giá trị bí mật của nó cũng phải mất theo.
fn forget_values(app: &App, entry: &TrashEntry, origin: &Origin) -> Result<(), ApiError> {
    if !matches!(origin.kind, Kind::Collection | Kind::Environment) {
        return Ok(());
    }
    let same = |other: &TrashEntry| {
        other.workspace == entry.workspace && other.origin["item"] == origin.item.as_str()
    };
    // Phần tử có thể đã được Git đưa về với đúng ID cũ, và lúc đó giá trị của nó vẫn đang được dùng.
    let is_live = app.space(&entry.workspace).is_some_and(|space| {
        space
            .edit(app, |files| files.get(&origin.item).map(drop))
            .is_ok()
    });
    if is_live || app.db().trash()?.iter().any(same) {
        return Ok(());
    }
    app.db().forget_scope(&entry.workspace, &origin.item)?;
    let owner = crate::values::secret_owner(&entry.workspace, &origin.item);
    Ok(app.db().remove_secrets(&owner)?)
}

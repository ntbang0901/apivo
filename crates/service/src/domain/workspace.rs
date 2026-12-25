use std::{collections::BTreeMap, path::PathBuf};

use s1post_local::RecentWorkspace;
use s1post_store::{Doc, Entry, GLOBALS, Kind, Manifest, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    domain::trash,
    route::{Nothing, Route},
    space::Space,
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("workspace.recent", recent),
        Route::new("workspace.inspect", inspect),
        Route::new("workspace.create", create),
        Route::new("workspace.open", open),
        Route::new("workspace.close", close),
        Route::new("workspace.forget", forget),
        Route::new("workspace.info", info),
        Route::new("workspace.update", update),
        Route::new("workspace.tree", tree),
        Route::new("workspace.nodes", nodes),
        Route::new("workspace.reload", reload),
    ]
}

#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceInfo {
    id: String,
    name: String,
    path: String,
    description: String,
}

impl WorkspaceInfo {
    fn of(files: &Workspace) -> Self {
        let manifest = files.manifest();
        Self {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            path: files.root().display().to_string(),
            description: manifest.description.clone(),
        }
    }
}

async fn recent(ctx: Ctx, _: Nothing) -> Result<Vec<RecentWorkspace>, ApiError> {
    Ok(ctx.db().recent_workspaces()?)
}

#[derive(Deserialize, TS)]
struct InspectFolder {
    path: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct FolderInfo {
    exists: bool,
    is_workspace: bool,
    /// Có file khác bên trong. Vẫn tạo workspace được, ví dụ trong một repo code.
    has_files: bool,
}

async fn inspect(_: Ctx, params: InspectFolder) -> Result<FolderInfo, ApiError> {
    let path = PathBuf::from(params.path);
    Ok(FolderInfo {
        exists: path.is_dir(),
        is_workspace: Workspace::is_workspace(&path),
        has_files: path
            .read_dir()
            .is_ok_and(|mut entries| entries.next().is_some()),
    })
}

#[derive(Deserialize, TS)]
struct CreateWorkspace {
    path: String,
    name: String,
}

async fn create(ctx: Ctx, params: CreateWorkspace) -> Result<WorkspaceInfo, ApiError> {
    let name = params.name.trim().to_owned();
    if name.is_empty() {
        return Err(ApiError::invalid("workspace phải có tên"));
    }
    let files =
        tokio::task::spawn_blocking(move || Workspace::create(params.path, &name)).await??;
    enter(&ctx, files)
}

#[derive(Deserialize, TS)]
struct OpenWorkspace {
    path: String,
}

async fn open(ctx: Ctx, params: OpenWorkspace) -> Result<WorkspaceInfo, ApiError> {
    let path = PathBuf::from(&params.path);
    if !Workspace::is_workspace(&path) {
        return Err(ApiError::not_found(format!(
            "{} không phải là một workspace của s1post",
            params.path
        )));
    }
    let files = tokio::task::spawn_blocking(move || Workspace::open(path)).await??;
    enter(&ctx, files)
}

fn enter(ctx: &Ctx, files: Workspace) -> Result<WorkspaceInfo, ApiError> {
    let info = WorkspaceInfo::of(&files);
    // Cửa sổ khác đang mở chính thư mục này thì dùng chung, để hai cửa sổ luôn thấy cùng dữ liệu.
    let shared = ctx
        .app
        .space(&info.id)
        .is_some_and(|space| space.root == files.root());
    if !shared {
        ctx.app.add_space(Space::open(&ctx.app, files)?);
    }
    ctx.db()
        .remember_workspace(&info.id, &info.path, &info.name)?;
    trash::sweep(&ctx.app);
    Ok(info)
}

async fn close(ctx: Ctx, _: Nothing) -> Result<(), ApiError> {
    ctx.app.close_space(&ctx.space()?.id);
    Ok(())
}

#[derive(Deserialize, TS)]
struct ForgetWorkspace {
    id: String,
}

async fn forget(ctx: Ctx, params: ForgetWorkspace) -> Result<(), ApiError> {
    Ok(ctx.db().forget_workspace(&params.id)?)
}

async fn info(ctx: Ctx, _: Nothing) -> Result<WorkspaceInfo, ApiError> {
    ctx.files(|files| Ok(WorkspaceInfo::of(files))).await
}

#[derive(Deserialize, TS)]
struct UpdateWorkspace {
    name: String,
    description: String,
}

async fn update(ctx: Ctx, params: UpdateWorkspace) -> Result<WorkspaceInfo, ApiError> {
    let info = ctx
        .files(|files| {
            let manifest = Manifest {
                name: params.name,
                description: params.description,
                ..files.manifest().clone()
            };
            files.set_manifest(manifest)?;
            Ok(WorkspaceInfo::of(files))
        })
        .await?;
    ctx.db()
        .remember_workspace(&info.id, &info.path, &info.name)?;
    Ok(info)
}

/// Một phần tử trong cây, chỉ gồm những gì sidebar cần hiện.
#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TreeNode {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub parent: Option<String>,
    pub children: Vec<String>,
    pub revision: String,
    /// Chỉ có ở request.
    pub method: Option<String>,
    pub url: Option<String>,
    pub tags: Vec<String>,
    pub status: Option<String>,
    pub color: Option<String>,
    pub examples: Vec<ExampleNode>,
    /// Bản gốc mà request này theo.
    #[ts(optional = nullable)]
    pub link: Option<LinkNode>,
    /// Vì sao không đọc được file. Phần tử hỏng vẫn hiện để người dùng sửa.
    pub problem: Option<FileProblem>,
}

#[derive(Clone, Serialize, TS)]
pub(crate) struct LinkNode {
    to: String,
    /// Không còn thấy bản gốc trong workspace.
    lost: bool,
}

#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExampleNode {
    id: String,
    name: String,
    status: u16,
}

#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileProblem {
    message: String,
    line: Option<u64>,
    column: Option<u64>,
    path: String,
}

impl TreeNode {
    pub fn of(entry: &Entry) -> Self {
        let mut node = Self {
            id: entry.id.clone(),
            kind: entry.kind,
            name: entry.doc.name().to_owned(),
            parent: entry.parent.clone(),
            children: entry.children.clone(),
            revision: entry.revision.clone(),
            method: None,
            url: None,
            tags: vec![],
            status: None,
            color: None,
            examples: vec![],
            link: None,
            problem: entry.problem.as_ref().map(|problem| FileProblem {
                message: problem.message.clone(),
                line: problem.line,
                column: problem.column,
                path: entry.path.display().to_string(),
            }),
        };
        let filled = |text: &String| Some(text.clone()).filter(|text| !text.is_empty());
        match entry.doc.as_ref() {
            Doc::Collection(doc) => {
                node.tags = doc.tags.clone();
                node.status = filled(&doc.status);
            }
            Doc::Folder(doc) => node.tags = doc.tags.clone(),
            Doc::Request(doc) => {
                node.method = Some(doc.method.clone());
                node.url = Some(doc.url.clone());
                node.tags = doc.tags.clone();
                node.link = doc.link.as_ref().map(|link| LinkNode {
                    to: link.to.clone(),
                    lost: entry.lost_origin,
                });
                node.examples = doc
                    .examples
                    .iter()
                    .map(|example| ExampleNode {
                        id: example.id.clone(),
                        name: example.name.clone(),
                        status: example.response.status,
                    })
                    .collect();
            }
            Doc::Environment(doc) => node.color = filled(&doc.color),
        }
        node
    }
}

#[derive(Serialize, TS)]
pub(crate) struct TreeView {
    /// ID theo thứ tự hiện trong sidebar.
    collections: Vec<String>,
    environments: Vec<String>,
    nodes: BTreeMap<String, TreeNode>,
}

async fn tree(ctx: Ctx, _: Nothing) -> Result<TreeView, ApiError> {
    ctx.files(|files| {
        let mut nodes = BTreeMap::new();
        let mut waiting: Vec<String> = files
            .collections()
            .iter()
            .chain(files.environments())
            .cloned()
            .collect();
        waiting.push(GLOBALS.into());
        while let Some(id) = waiting.pop() {
            let node = TreeNode::of(files.get(&id)?);
            waiting.extend(node.children.iter().cloned());
            nodes.insert(id, node);
        }
        Ok(TreeView {
            collections: files.collections().to_vec(),
            environments: files.environments().to_vec(),
            nodes,
        })
    })
    .await
}

#[derive(Deserialize, TS)]
struct NodesParams {
    ids: Vec<String>,
}

/// Chỉ đọc vài phần tử, dùng sau khi lưu để khỏi tải lại cả cây. ID không còn thì bị bỏ qua.
async fn nodes(ctx: Ctx, params: NodesParams) -> Result<Vec<TreeNode>, ApiError> {
    ctx.files(move |files| {
        let found = params.ids.iter().filter_map(|id| files.get(id).ok());
        Ok(found.map(TreeNode::of).collect())
    })
    .await
}

/// Đọc lại thư mục, dùng khi hệ điều hành không báo được thay đổi, ví dụ trên ổ mạng.
async fn reload(ctx: Ctx, _: Nothing) -> Result<(), ApiError> {
    ctx.files(|files| files.reload().map(drop)).await
}

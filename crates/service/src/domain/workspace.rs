//! Workspace: tạo, mở, cài đặt, và cây đang hiện trong sidebar.

mod absorb;
mod adopt;
mod clone;
mod entry;
mod git;
mod known;
mod look;
mod place;
mod removal;
pub(crate) mod scratch;
mod template;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use s1post_core::APP_NAME;
use s1post_store::{Doc, Entry, GLOBALS, Kind, Manifest, MockAnswers, StoreError, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    domain::mock,
    route::{Nothing, Route},
};

pub use clone::CloneStage;
pub(crate) use clone::Clones;
use entry::enter;
pub(crate) use entry::{real, visit};
use look::Look;
pub(crate) use place::{expand, refuse_home};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("workspace.list", known::list),
        Route::new("workspace.details", known::details),
        Route::new("workspace.star", known::star),
        Route::new("workspace.archive", known::archive),
        Route::new("workspace.forget", known::forget),
        Route::new("workspace.inspect", place::inspect),
        Route::new("workspace.suggest", place::suggest),
        Route::new("workspace.locate", place::locate),
        Route::new("workspace.move", place::relocate),
        Route::new("workspace.removal", removal::removal),
        Route::new("workspace.remove", removal::remove),
        Route::new("workspace.clone", clone::clone),
        Route::new("workspace.stopClone", clone::stop),
        Route::new("workspace.create", create),
        Route::new("workspace.scratch", scratch::enter),
        Route::new("workspace.scratchContents", scratch::contents),
        Route::new("workspace.adopt", adopt::adopt),
        Route::new("workspace.absorb", absorb::absorb),
        Route::new("workspace.unabsorb", absorb::unabsorb),
        Route::new("workspace.open", open),
        Route::new("workspace.peek", peek),
        Route::new("workspace.close", close),
        Route::new("workspace.info", info),
        Route::new("workspace.update", update),
        Route::new("workspace.setLook", look::set),
        Route::new("workspace.tree", tree),
        Route::new("workspace.nodes", nodes),
        Route::new("workspace.reload", reload),
    ]
}

/// Khóa trong `s1post.yaml` giữ ID môi trường được chọn sẵn cho người mới mở.
const ENVIRONMENT: &str = "environment";

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceInfo {
    /// Khóa trên máy này. Hai bản chép của một thư mục có khóa khác nhau.
    id: String,
    name: String,
    path: String,
    description: String,
    /// Môi trường được chọn sẵn, nằm trong `s1post.yaml`.
    environment: Option<String>,
    /// Màu nằm trong `s1post.yaml`, ai mở workspace cũng thấy.
    shared_look: Option<Look>,
    /// Màu chỉ dùng trên máy này, thắng màu chung.
    own_look: Option<Look>,
    /// Khu nháp: giao diện tự đặt tên theo ngôn ngữ và mời chuyển sang một workspace thật.
    scratch: bool,
}

impl WorkspaceInfo {
    fn of(id: &str, files: &Workspace) -> Self {
        let manifest = files.manifest();
        let environment = manifest.extra.get(ENVIRONMENT).and_then(Value::as_str);
        Self {
            id: id.to_owned(),
            name: manifest.name.clone(),
            path: files.root().display().to_string(),
            description: manifest.description.clone(),
            environment: environment.map(str::to_owned),
            shared_look: Look::shared(manifest),
            own_look: None,
            scratch: false,
        }
    }

    /// Những gì chỉ máy này biết về workspace.
    fn on_this_machine(mut self, ctx: &Ctx) -> Result<Self, ApiError> {
        let row = ctx.db().workspace(&self.id)?;
        self.own_look = row.and_then(|row| Look::read(row.look.as_ref()?));
        self.scratch = scratch::holds(ctx, Path::new(&self.path));
        Ok(self)
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct CreateWorkspace {
    path: String,
    name: String,
    /// Bỏ trống là workspace trống.
    template: Option<template::Template>,
}

async fn create(ctx: Ctx, params: CreateWorkspace) -> Result<WorkspaceInfo, ApiError> {
    let name = params.name.trim().to_owned();
    if name.is_empty() {
        return Err(ApiError::invalid("the workspace needs a name"));
    }
    let root = place::expand(&params.path)?;
    place::refuse_home(&root)?;
    let files = tokio::task::spawn_blocking(move || match params.template {
        Some(template) => template.create(&root, &name),
        None => Workspace::create(root, &name),
    })
    .await??;
    enter(&ctx, files)
}

#[derive(Deserialize, TS)]
struct OpenWorkspace {
    path: String,
}

async fn open(ctx: Ctx, params: OpenWorkspace) -> Result<WorkspaceInfo, ApiError> {
    let files = read(place::expand(&params.path)?).await?;
    let info = enter(&ctx, files)?;
    let opened = Ctx {
        space: ctx.app.space(&info.id),
        app: ctx.app.clone(),
        monitor: None,
    };
    // Dọn không được thì vẫn phải mở được workspace.
    if let Err(error) = mock::forget_stale(&opened).await {
        let note = format!(
            "could not remove an old mock address: {}",
            crate::diary::scrub(&error.message)
        );
        ctx.app.diary().note(&note);
    }
    Ok(info)
}

/// Cây của một workspace khác, để chọn những gì muốn lấy từ đó.
async fn peek(_: Ctx, params: place::FolderPath) -> Result<TreeView, ApiError> {
    let files = read(place::expand(&params.path)?).await?;
    Ok(TreeView::of(&files)?)
}

/// Đọc cả một workspace, đang mở hay không.
async fn read(root: PathBuf) -> Result<Workspace, ApiError> {
    tokio::task::spawn_blocking(move || {
        if Workspace::is_workspace(&root) {
            return Ok(Workspace::open(root)?);
        }
        let shown = root.display();
        Err(ApiError::not_found(if root.is_dir() {
            format!("{shown} is not an {APP_NAME} workspace")
        } else {
            format!("cannot find the directory {shown}")
        }))
    })
    .await?
}

/// Cửa sổ này thôi dùng workspace.
async fn close(ctx: Ctx, _: Nothing) -> Result<(), ApiError> {
    ctx.app.leave_space(&ctx.space()?.id);
    Ok(())
}

async fn info(ctx: Ctx, _: Nothing) -> Result<WorkspaceInfo, ApiError> {
    let id = ctx.space()?.id.clone();
    let info = ctx.files(move |files| Ok(WorkspaceInfo::of(&id, files)));
    info.await?.on_this_machine(&ctx)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct UpdateWorkspace {
    /// Bỏ trống là workspace đang mở.
    id: Option<String>,
    name: Option<String>,
    description: Option<String>,
    /// Chuỗi trống là không chọn sẵn môi trường nào.
    environment: Option<String>,
}

async fn update(ctx: Ctx, params: UpdateWorkspace) -> Result<WorkspaceInfo, ApiError> {
    let name = params.name.map(|name| name.trim().to_owned());
    if name.as_ref().is_some_and(String::is_empty) {
        return Err(ApiError::invalid("the workspace needs a name"));
    }
    let id = match params.id {
        Some(id) => id,
        None => ctx.space()?.id.clone(),
    };
    if name.is_some() {
        scratch::refuse(&ctx, &known::row(&ctx, &id)?.path)?;
    }
    change_manifest(&ctx, &id, move |manifest| {
        if let Some(name) = name {
            manifest.name = name;
        }
        if let Some(description) = params.description {
            manifest.description = description;
        }
        match params.environment {
            Some(id) if id.is_empty() => drop(manifest.extra.remove(ENVIRONMENT)),
            Some(id) => drop(manifest.extra.insert(ENVIRONMENT.into(), id.into())),
            None => {}
        }
    })
    .await
}

/// Sửa `s1post.yaml` của một workspace đã biết rồi báo cho mọi cửa sổ.
async fn change_manifest(
    ctx: &Ctx,
    id: &str,
    change: impl FnOnce(&mut Manifest) + Send + 'static,
) -> Result<WorkspaceInfo, ApiError> {
    let row = known::row(ctx, id)?;
    let key = row.id.clone();
    let work = move |files: &mut Workspace| {
        // Giữ những gì vừa được sửa bằng tay hoặc do Git kéo về.
        files.reload_manifest()?;
        let mut manifest = files.manifest().clone();
        change(&mut manifest);
        files.set_manifest(manifest)?;
        Ok::<_, StoreError>(WorkspaceInfo::of(&key, files))
    };
    let info = match ctx.app.space(&row.id) {
        Some(space) => {
            let ctx = Ctx {
                space: Some(space),
                ..ctx.clone()
            };
            ctx.files(work).await?
        }
        None => {
            let mut files = read(PathBuf::from(&row.path)).await?;
            tokio::task::spawn_blocking(move || work(&mut files)).await??
        }
    };
    ctx.db().rename_workspace(&row.id, &info.name)?;
    ctx.app.emit(Some(row.id), AppEvent::WorkspaceChanged);
    ctx.app.emit(None, AppEvent::WorkspacesChanged);
    info.on_this_machine(ctx)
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
    /// Chỉ có ở collection: ID những environment được ghim vào nó, cái đầu là mặc định.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub environments: Vec<String>,
    /// Chỉ có ở environment: ID environment mà nó lấy thêm biến.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub extends: Option<String>,
    /// Chỉ có ở dataset: nguồn và view, để gợi ý và ô chọn khỏi phải hỏi thêm.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<DatasetPart>>", optional)]
    pub parts: Vec<DatasetPart>,
    /// Chỉ có ở mock.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mock: Option<MockNode>,
    /// Vì sao không đọc được file. Phần tử hỏng vẫn hiện để người dùng sửa.
    pub problem: Option<FileProblem>,
}

#[derive(Clone, Serialize, TS)]
pub(crate) struct DatasetPart {
    id: String,
    name: String,
    kind: PartOf,
}

#[derive(Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PartOf {
    Source,
    View,
}

#[derive(Clone, Serialize, TS)]
pub(crate) struct MockNode {
    collection: Option<String>,
    port: u16,
    answers: MockAnswers,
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
    /// Được so với response sau mỗi lần gửi.
    baseline: bool,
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
            environments: vec![],
            extends: None,
            parts: vec![],
            mock: None,
            problem: entry.problem.as_ref().map(|problem| FileProblem {
                message: problem.message.clone(),
                line: problem.line,
                column: problem.column,
                path: entry.path.display().to_string(),
            }),
        };
        let filled = |text: &String| Some(text.clone()).filter(|text| !text.is_empty());
        if let Some(common) = entry.doc.common() {
            node.url = Some(common.url.to_owned());
        }
        node.tags = entry.doc.tags().to_vec();
        match entry.doc.as_ref() {
            Doc::Mock(doc) => {
                node.mock = Some(MockNode {
                    collection: doc.collection.clone(),
                    port: doc.port,
                    answers: doc.answers,
                });
            }
            Doc::Collection(doc) => {
                node.status = filled(&doc.status);
                node.environments.clone_from(&doc.environments);
            }
            Doc::Folder(_) | Doc::WebSocket(_) | Doc::Grpc(_) => {}
            Doc::Request(doc) => {
                node.method = Some(doc.method.clone());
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
                        baseline: example.baseline,
                    })
                    .collect();
            }
            Doc::Environment(doc) => {
                node.color = filled(&doc.color);
                node.extends.clone_from(&doc.extends);
            }
            Doc::Dataset(doc) => {
                let sources = doc
                    .sources
                    .iter()
                    .map(|one| (&one.id, &one.name, PartOf::Source));
                let views = doc
                    .views
                    .iter()
                    .map(|one| (&one.id, &one.name, PartOf::View));
                node.parts = (sources.chain(views))
                    .map(|(id, name, kind)| DatasetPart {
                        id: id.clone(),
                        name: name.clone(),
                        kind,
                    })
                    .collect();
            }
        }
        node
    }
}

#[derive(Serialize, TS)]
pub(crate) struct TreeView {
    /// ID theo thứ tự hiện trong sidebar.
    collections: Vec<String>,
    environments: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    datasets: Vec<String>,
    mocks: Vec<String>,
    nodes: BTreeMap<String, TreeNode>,
}

impl TreeView {
    fn of(files: &Workspace) -> Result<Self, StoreError> {
        let mut nodes = BTreeMap::new();
        let mut waiting: Vec<String> = files
            .collections()
            .iter()
            .chain(files.environments())
            .chain(files.datasets())
            .chain(files.mocks())
            .cloned()
            .collect();
        waiting.push(GLOBALS.into());
        while let Some(id) = waiting.pop() {
            let node = TreeNode::of(files.get(&id)?);
            waiting.extend(node.children.iter().cloned());
            nodes.insert(id, node);
        }
        Ok(Self {
            collections: files.collections().to_vec(),
            environments: files.environments().to_vec(),
            datasets: files.datasets().to_vec(),
            mocks: files.mocks().to_vec(),
            nodes,
        })
    }
}

async fn tree(ctx: Ctx, _: Nothing) -> Result<TreeView, ApiError> {
    ctx.files(|files| TreeView::of(files)).await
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

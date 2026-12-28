//! Nối một workspace với server, hoặc tải một workspace trên server về.

use std::{collections::BTreeMap, fs, sync::Arc};

use s1post_git::Git;
use s1post_local::SyncLink;
use s1post_remote::Remote;
use s1post_store::Workspace;
use s1post_sync::{Call, Heard, MANIFEST, Node, Tracked};
use s1post_wire::{Pull, Remote as Item};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    round::{self, Outcome},
    session::Session,
    state::LinkState,
    view::{current, run_now},
};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        remote::{connect, failure},
        workspace,
    },
    route::Route,
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("sync.preview", preview),
        Route::new("sync.connect", join),
        Route::new("sync.checkout", checkout),
    ]
}

/// Mọi phần tử đang sống của một workspace trên server.
async fn fetch(remote: &Remote, workspace: &str) -> Result<BTreeMap<String, Item>, ApiError> {
    let unexpected = || ApiError::refused("the server gave an unexpected answer, try again");
    let gone = || {
        ApiError::not_found(
            "this workspace is no longer on the server, or you are not allowed to see it",
        )
    };
    let call = |call| async { remote.call(workspace, call).await.map_err(failure) };
    let chain = match call(Call::Chain).await? {
        Heard::Chain(chain) => chain,
        Heard::Gone => return Err(gone()),
        _ => return Err(unexpected()),
    };
    let epoch = chain.last().map(|one| one.id.clone()).unwrap_or_default();
    let mut pull = Pull {
        epoch,
        view: String::new(),
        after: 0,
        limit: None,
        began: None,
    };
    let mut found = BTreeMap::new();
    for _ in 0..10_000 {
        match call(Call::Pull(pull.clone())).await? {
            Heard::Resync { view, seq } => {
                (pull.view, pull.after, pull.began) = (view, 0, Some(seq));
                found.clear();
            }
            Heard::Page(page) => {
                for item in page.items.into_iter().filter_map(|news| news.item) {
                    found.insert(item.id.clone(), item);
                }
                if !page.more {
                    found.retain(|_, item| !item.deleted);
                    return Ok(found);
                }
                pull.after = page.next;
            }
            Heard::Gone => return Err(gone()),
            _ => return Err(unexpected()),
        }
    }
    Err(unexpected())
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct Preview {
    server: String,
    /// Workspace có sẵn trên server. Bỏ trống là tạo mới.
    workspace: Option<String>,
}

/// Nối rồi thì sẽ ra sao.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct Comparison {
    here: u32,
    there: u32,
    /// Có ở cả hai bên và giống hệt.
    same: u32,
    /// Có ở cả hai bên mà khác: nối xong sẽ được hỏi.
    differ: u32,
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

async fn preview(ctx: Ctx, params: Preview) -> Result<Comparison, ApiError> {
    let there = match &params.workspace {
        Some(workspace) => {
            let (remote, _) = connect(&ctx.app, &params.server)?;
            fetch(&remote, workspace).await?
        }
        None => BTreeMap::new(),
    };
    let local = ctx.files(|files| Tracked::default().look(files)).await?;
    // Tên workspace không phải thứ người dùng đếm.
    let items =
        |ids: &mut dyn Iterator<Item = &String>| count(ids.filter(|id| *id != MANIFEST).count());
    let shared = (local.iter())
        .filter(|(id, _)| *id != MANIFEST)
        .filter_map(|(id, node)| Some((node, there.get(id)?)));
    let (same, differ): (Vec<_>, Vec<_>) =
        shared.partition(|(node, item)| node.content == item.content);
    Ok(Comparison {
        here: items(&mut local.keys()),
        there: items(&mut there.keys()),
        same: count(same.len()),
        differ: count(differ.len()),
    })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct Join {
    server: String,
    workspace: Option<String>,
}

fn link(ctx: &Ctx, local: &str, server: &str, workspace: &str, mode: &str) -> Result<(), ApiError> {
    let (_, session) = connect(&ctx.app, server)?;
    ctx.db().connect_sync(&SyncLink {
        workspace: local.to_owned(),
        remote: server.to_owned(),
        account: session.account,
        remote_workspace: workspace.to_owned(),
        mode: mode.to_owned(),
        branch: None,
        cursor: 0,
        seen: 0,
        view: String::new(),
        chain: "[]".into(),
        paused: false,
        synced_at: None,
    })?;
    Ok(())
}

async fn join(ctx: Ctx, params: Join) -> Result<LinkState, ApiError> {
    let space = ctx.space()?.clone();
    if workspace::scratch::holds(&ctx, &space.root) {
        return Err(ApiError::refused(
            "the scratch space cannot be connected. Create a workspace from it first",
        ));
    }
    let hub = ctx.app.sync();
    let _one = hub.joining.lock().await;
    if ctx.db().sync_link(&space.id)?.is_some() {
        return Err(ApiError::refused(
            "this workspace is already connected to a server. Disconnect it first",
        ));
    }
    let (remote, _) = connect(&ctx.app, &params.server)?;
    let workspace = match params.workspace {
        Some(id) => id,
        None => {
            let name = ctx.files(|files| Ok(files.manifest().name.clone())).await?;
            remote.create_workspace(&name).await.map_err(failure)?.id
        }
    };
    // Đổi nhánh Git đổi hàng trăm file, tự gửi là đẩy nhầm cho cả nhóm.
    let mode = if Git::repo_of(&space.root).is_some() {
        "manual"
    } else {
        "auto"
    };
    link(&ctx, &space.id, &params.server, &workspace, mode)?;
    let done = run_now(&ctx).await;
    ctx.app.emit(None, crate::AppEvent::RemotesChanged);
    match done {
        Ok(state) => Ok(state),
        // Đã nối rồi thì trạng thái đồng bộ nói chỗ hỏng.
        Err(_) => current(&ctx),
    }
}

#[derive(Deserialize, TS)]
struct Checkout {
    server: String,
    workspace: String,
    /// Thư mục mới để tải về.
    path: String,
}

#[derive(Serialize, TS)]
struct CheckedOut {
    path: String,
    /// Đã về đủ. Mạng đứt giữa chừng thì phần còn lại về khi workspace được mở.
    complete: bool,
}

async fn checkout(ctx: Ctx, params: Checkout) -> Result<CheckedOut, ApiError> {
    let root = workspace::expand(&params.path)?;
    workspace::refuse_home(&root)?;
    let is_used = fs::read_dir(&root).is_ok_and(|mut entries| entries.next().is_some());
    if is_used {
        return Err(ApiError::refused(
            "this folder already has files. Choose an empty folder or one that does not exist yet",
        ));
    }
    let (remote, _) = connect(&ctx.app, &params.server)?;
    let there = fetch(&remote, &params.workspace).await?;
    let manifest = there.get(MANIFEST).map(|item| Node {
        kind: item.kind.clone(),
        place: item.place.clone(),
        content: item.content.clone(),
        broken: false,
    });
    let spaces = remote.workspaces().await.map_err(failure)?;
    let shared = spaces.into_iter().find(|one| one.id == params.workspace);
    let name = shared
        .and_then(|one| one.name)
        .unwrap_or_else(|| "Workspace".into());
    let made = root.clone();
    tokio::task::spawn_blocking(move || {
        let mut files = Workspace::create(made, &name)?;
        // Tên và mô tả lấy của server ngay, kẻo lượt ghép đầu hỏi về thứ người dùng chưa từng gõ.
        if let Some(node) = manifest {
            Tracked::default().put(&mut files, MANIFEST, &node)?;
        }
        Ok::<_, s1post_store::StoreError>(())
    })
    .await??;
    let opened = ctx.at(Some(root.display().to_string())).await?;
    let space = opened.space()?.clone();
    let mode = "auto";
    link(&opened, &space.id, &params.server, &params.workspace, mode)?;
    let session = Arc::new(Session::new(space.id.clone()));
    let outcome = round::run(&ctx.app, &space, &session).await?;
    ctx.app.emit(None, crate::AppEvent::RemotesChanged);
    Ok(CheckedOut {
        path: root.display().to_string(),
        complete: outcome == Outcome::Done,
    })
}

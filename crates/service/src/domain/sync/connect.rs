//! Connects a workspace to a server, or downloads one from it.

use std::{collections::BTreeMap, fs, sync::Arc};

use apivo_git::Git;
use apivo_local::SyncLink;
use apivo_remote::Remote;
use apivo_store::Workspace;
use apivo_sync::{Call, Heard, MANIFEST, Node, Tracked};
use apivo_wire::{Pull, Remote as Item};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    access::Sharing,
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

/// Every live item of a workspace on the server.
async fn fetch(remote: &Remote, workspace: &str) -> Result<BTreeMap<String, Item>, ApiError> {
    let unexpected = || ApiError::refused("the server returned an unexpected response; try again");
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
    /// An existing server workspace. Empty creates one.
    workspace: Option<String>,
}

/// What connecting would do.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct Comparison {
    here: u32,
    there: u32,
    /// On both sides and identical.
    same: u32,
    /// On both sides but different: asked after connecting.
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
    // The workspace name is not something users count.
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
    /// Who else can open the workspace being created. Ignored when joining one.
    access: Option<Sharing>,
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
            let open_to = params.access.unwrap_or(Sharing::Private).into();
            remote
                .create_workspace(&name, open_to)
                .await
                .map_err(failure)?
                .id
        }
    };
    // Switching Git branches changes hundreds of files; sending on its own would push mistakes to
    // the team.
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
        // Already connected, so the sync status says what is wrong.
        Err(_) => current(&ctx),
    }
}

#[derive(Deserialize, TS)]
struct Checkout {
    server: String,
    workspace: String,
    /// A new directory to download into.
    path: String,
}

#[derive(Serialize, TS)]
struct CheckedOut {
    path: String,
    /// All arrived. If the network drops midway the rest arrives when the workspace is opened.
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
        // Take name and description from the server at once, or the first merge asks about what the
        // user never typed.
        if let Some(node) = manifest {
            Tracked::default().put(&mut files, MANIFEST, &node)?;
        }
        Ok::<_, apivo_store::StoreError>(())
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

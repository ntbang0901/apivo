//! Đường HTTP của đẩy, kéo, bản cũ và workspace. Mỗi việc hỏi quyền lại trong giao dịch của nó.

use axum::http::Method;
use s1post_access::{Caller, Pass, need};
use s1post_wire::{Answer, At, Epoch, News, Page, Pull, Push, Remote, WorkspaceInfo};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{pull::Reading, push, versions::Version, workspaces};
use crate::{
    account::{login::Done, me::Nothing},
    data::epoch,
    door::{Call, Endpoint, Target, error::Trouble},
};

#[derive(Serialize, JsonSchema)]
struct Items {
    items: Vec<News>,
}

#[derive(Deserialize, JsonSchema)]
struct Range {
    #[serde(default)]
    before: Option<i64>,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
struct New {
    name: String,
    #[serde(default)]
    id: Option<String>,
}

pub fn endpoints() -> Vec<Endpoint> {
    const ONE: &str = "/api/v1/workspaces/{ws}";
    vec![
        Endpoint::session(
            Method::GET,
            "/api/v1/workspaces",
            "Các workspace vào được",
            list,
        ),
        Endpoint::key(
            Method::POST,
            "/api/v1/workspaces",
            Target::Team,
            "Tạo workspace",
            create,
        ),
        Endpoint::key(Method::GET, ONE, Target::Inside, "Một workspace", read_one),
        Endpoint::key(
            Method::PATCH,
            ONE,
            Target::Workspace,
            "Đổi workspace",
            change,
        ),
        Endpoint::key(
            Method::DELETE,
            ONE,
            Target::Workspace,
            "Xóa workspace",
            remove,
        ),
        Endpoint::key(
            Method::POST,
            "/api/v1/workspaces/{ws}/restore",
            Target::Removed,
            "Lấy lại workspace đã xóa",
            restore,
        ),
        Endpoint::key(
            Method::POST,
            "/api/v1/workspaces/{ws}/push",
            Target::Inside,
            "Đẩy thay đổi; từng phần tử hỏi quyền sửa, tạo hay xóa",
            send,
        ),
        Endpoint::key(
            Method::GET,
            "/api/v1/workspaces/{ws}/pull",
            Target::Inside,
            "Kéo thay đổi của những phần tử được đọc",
            pull,
        ),
        Endpoint::key(
            Method::GET,
            "/api/v1/workspaces/{ws}/chain",
            Target::Inside,
            "Các đời của server",
            chain,
        ),
        Endpoint::key(
            Method::POST,
            "/api/v1/workspaces/{ws}/at",
            Target::Inside,
            "Phần tử như lúc server ở một số thứ tự",
            at,
        ),
        Endpoint::key(
            Method::GET,
            "/api/v1/workspaces/{ws}/items/{id}/versions",
            Target::Item,
            "Các bản cũ của một phần tử",
            versions,
        ),
        Endpoint::key(
            Method::GET,
            "/api/v1/workspaces/{ws}/items/{id}/versions/{seq}",
            Target::Item,
            "Một bản cũ",
            version,
        ),
    ]
}

/// Đọc trong một giao dịch, với quyền của người gọi lúc này.
async fn reading<T: Send + 'static>(
    call: &Call,
    work: impl FnOnce(&Reading) -> Result<T, Trouble> + Send + 'static,
) -> Result<T, Trouble> {
    let workspace = call.spot.workspace.clone();
    let blobs = call.app.store.blobs.clone();
    call.read(move |db, access, who| {
        let pass = access.enter(who, &workspace)?;
        work(&Reading {
            db,
            blobs: &blobs,
            now: access.now,
            who,
            pass: &pass,
        })
    })
    .await
}

async fn info(call: &Call, workspace: String) -> Result<WorkspaceInfo, Trouble> {
    call.read(move |db, access, who| {
        let pass = access.enter(who, &workspace)?;
        workspaces::info(db, access.now, who, &pass)
    })
    .await
}

async fn list(call: Call, _: Caller, _: Nothing) -> Result<Vec<WorkspaceInfo>, Trouble> {
    call.read(|db, access, who| workspaces::list(db, access.now, who))
        .await
}

async fn create(
    call: Call,
    _: Pass<need::CreateWorkspace>,
    new: New,
) -> Result<WorkspaceInfo, Trouble> {
    let spot = call.spot.clone();
    let id = call
        .write(move |tx, access, who| {
            let pass = spot.pass::<need::CreateWorkspace>(access, who)?;
            let team = pass.path.team.as_deref().ok_or_else(Trouble::not_found)?;
            workspaces::create(
                tx,
                team,
                &who.account,
                Some(&who.credential),
                new.id.as_deref(),
                &new.name,
            )
        })
        .await?;
    // Đọc lại khóa: vai trò Admin vừa cấp chưa có trong lần đọc trước.
    info(&call, id).await
}

async fn read_one(call: Call, _: Pass<need::See>, _: Nothing) -> Result<WorkspaceInfo, Trouble> {
    info(&call, call.spot.workspace.clone()).await
}

async fn change(
    call: Call,
    _: Pass<need::Settings>,
    change: workspaces::Change,
) -> Result<WorkspaceInfo, Trouble> {
    let spot = call.spot.clone();
    call.write(move |tx, access, who| workspaces::change(tx, &spot.pass(access, who)?, &change))
        .await?;
    info(&call, call.spot.workspace.clone()).await
}

async fn remove(call: Call, _: Pass<need::Settings>, _: Nothing) -> Result<Done, Trouble> {
    let spot = call.spot.clone();
    call.write(move |tx, access, who| workspaces::remove(tx, &spot.pass(access, who)?, true))
        .await?;
    Ok(Done {})
}

async fn restore(
    call: Call,
    _: Pass<need::Settings>,
    _: Nothing,
) -> Result<WorkspaceInfo, Trouble> {
    let spot = call.spot.clone();
    call.write(move |tx, access, who| workspaces::remove(tx, &spot.pass(access, who)?, false))
        .await?;
    info(&call, call.spot.workspace.clone()).await
}

async fn send(call: Call, _: Pass<need::See>, pack: Push) -> Result<Answer, Trouble> {
    let workspace = call.spot.workspace.clone();
    call.write(move |tx, access, who| {
        let pass = access.enter(who, &workspace)?;
        push::push(tx, who, &pass, &pack)
    })
    .await
}

async fn pull(call: Call, _: Pass<need::See>, asked: Pull) -> Result<Page, Trouble> {
    reading(&call, move |reading| reading.pull(&asked)).await
}

async fn chain(call: Call, _: Pass<need::See>, _: Nothing) -> Result<Vec<Epoch>, Trouble> {
    reading(&call, |reading| epoch::chain(reading.db)).await
}

async fn at(call: Call, _: Pass<need::See>, asked: At) -> Result<Items, Trouble> {
    let items = reading(&call, move |reading| reading.at(&asked)).await?;
    Ok(Items { items })
}

async fn versions(call: Call, _: Pass<need::Read>, range: Range) -> Result<Vec<Version>, Trouble> {
    let id = call.spot.item.clone();
    reading(&call, move |reading| {
        reading.versions(&id, range.before, range.limit)
    })
    .await
}

async fn version(call: Call, _: Pass<need::Read>, _: Nothing) -> Result<Remote, Trouble> {
    let id = call.spot.item.clone();
    let seq: i64 = call.spot.last.parse().map_err(|_| Trouble::not_found())?;
    reading(&call, move |reading| reading.version(&id, seq)).await
}

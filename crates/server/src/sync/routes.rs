//! HTTP routes for push, pull, old versions and workspaces. Each one asks for rights again inside
//! its own transaction.

use apivo_access::{Caller, Pass, need};
use apivo_wire::{Answer, At, Epoch, Page, Pull, Push, Recalled, Remote, Version, WorkspaceInfo};
use axum::http::Method;
use rusqlite::params;
use schemars::JsonSchema;
use serde::Deserialize;

use super::{pull::Reading, push, workspaces};
use crate::{
    account::{login::Done, me::Nothing},
    clock::DAY,
    data::epoch,
    door::{Call, Endpoint, Target, error::Trouble},
};

#[derive(Deserialize, JsonSchema)]
struct Range {
    #[serde(default)]
    before: Option<i64>,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct New {
    name: String,
    #[serde(default)]
    id: Option<String>,
    /// Who besides the creator can open it, set in the same step so it is never shared by halves.
    #[serde(default)]
    audience: Option<String>,
    #[serde(default)]
    team_role: Option<String>,
}

pub fn endpoints() -> Vec<Endpoint> {
    const ONE: &str = "/api/v1/workspaces/{ws}";
    vec![
        Endpoint::session(
            Method::GET,
            "/api/v1/workspaces",
            "List the workspaces you can access",
            list,
        ),
        Endpoint::key(
            Method::POST,
            "/api/v1/workspaces",
            Target::Team,
            "Create a workspace",
            create,
        ),
        Endpoint::key(
            Method::GET,
            ONE,
            Target::Inside,
            "Get a workspace",
            read_one,
        ),
        Endpoint::key(
            Method::PATCH,
            ONE,
            Target::Workspace,
            "Update a workspace",
            change,
        ),
        Endpoint::key(
            Method::DELETE,
            ONE,
            Target::Workspace,
            "Delete a workspace",
            remove,
        ),
        Endpoint::key(
            Method::POST,
            "/api/v1/workspaces/{ws}/restore",
            Target::Removed,
            "Restore a deleted workspace",
            restore,
        ),
        Endpoint::key(
            Method::POST,
            "/api/v1/workspaces/{ws}/push",
            Target::Inside,
            "Push changes; each item is checked for permission to edit, create or delete",
            send,
        ),
        Endpoint::key(
            Method::GET,
            "/api/v1/workspaces/{ws}/pull",
            Target::Inside,
            "Pull changes to the items you can read",
            pull,
        ),
        Endpoint::key(
            Method::GET,
            "/api/v1/workspaces/{ws}/chain",
            Target::Inside,
            "List the server's epochs",
            chain,
        ),
        Endpoint::key(
            Method::POST,
            "/api/v1/workspaces/{ws}/at",
            Target::Inside,
            "Items as they were at a sequence number",
            at,
        ),
        Endpoint::key(
            Method::GET,
            "/api/v1/workspaces/{ws}/items/{id}/versions",
            Target::Item,
            "List an item's old versions",
            versions,
        ),
        Endpoint::key(
            Method::GET,
            "/api/v1/workspaces/{ws}/items/{id}/versions/{seq}",
            Target::Item,
            "Get an old version",
            version,
        ),
    ]
}

/// Reads in one transaction, with the caller's rights as of now.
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
            let id = workspaces::create(
                tx,
                team,
                &who.account,
                Some(&who.credential),
                new.id.as_deref(),
                &new.name,
            )?;
            workspaces::open_to(tx, &id, new.audience.as_deref(), new.team_role.as_deref())?;
            Ok(id)
        })
        .await?;
    // Read the key again: the Admin role just granted was not in the earlier read.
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
    let (received, team) = call
        .write(move |tx, access, who| {
            let pass = access.enter(who, &workspace)?;
            let received = push::push(tx, who, &pass, &pack)?;
            Ok((received, pass.path.team.clone()))
        })
        .await?;
    if let Some(team) = team.filter(|_| !received.again) {
        count(&call, team, "push").await;
    }
    Ok(received.answer)
}

/// Adds to the daily counts in `runs.db`. A failed count leaves the work done all the same.
async fn count(call: &Call, team: String, meter: &'static str) {
    let now = call.app.clock.now();
    let counted = call
        .app
        .store
        .runs
        .run(move |tx| {
            tx.db.execute(
                "INSERT INTO usage (team, meter, day, count) VALUES (?1, ?2, ?3, 1)
                 ON CONFLICT (team, meter, day) DO UPDATE SET count = count + 1",
                params![team, meter, now / DAY],
            )?;
            Ok(())
        })
        .await;
    if let Err(error) = counted {
        call.app
            .log
            .error(now, Some(&call.request_id), &error.to_string());
    }
}

async fn pull(call: Call, _: Pass<need::See>, asked: Pull) -> Result<Page, Trouble> {
    reading(&call, move |reading| reading.pull(&asked)).await
}

async fn chain(call: Call, _: Pass<need::See>, _: Nothing) -> Result<Vec<Epoch>, Trouble> {
    reading(&call, |reading| epoch::chain(reading.db)).await
}

async fn at(call: Call, _: Pass<need::See>, asked: At) -> Result<Recalled, Trouble> {
    let items = reading(&call, move |reading| reading.at(&asked)).await?;
    Ok(Recalled { items })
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

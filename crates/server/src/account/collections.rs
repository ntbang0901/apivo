//! The collections of a workspace by name: what a key or a service account can be narrowed to.

use apivo_access::{Act, Pass, need};
use apivo_wire::CollectionName;
use axum::http::Method;
use rusqlite::{Connection, params};

use super::me::Nothing;
use crate::{
    data::blob::Blobs,
    door::{Call, Endpoint, Target, error::Trouble},
    sync::content,
};

pub fn endpoints() -> Vec<Endpoint> {
    vec![Endpoint::key(
        Method::GET,
        "/api/v1/workspaces/{ws}/collections",
        Target::Inside,
        "List the collections you can see in a workspace",
        list,
    )]
}

/// The name of the collection whose content is `hash`, empty when it has none.
pub(super) fn name_in(db: &Connection, blobs: &Blobs, hash: &str) -> Result<String, Trouble> {
    let (content, _) = content(db, blobs, hash)?;
    Ok(content
        .get("name")
        .and_then(|name| name.as_str())
        .unwrap_or_default()
        .to_owned())
}

async fn list(call: Call, _: Pass<need::See>, _: Nothing) -> Result<Vec<CollectionName>, Trouble> {
    let workspace = call.spot.workspace.clone();
    let blobs = call.app.store.blobs.clone();
    call.read(move |db, access, who| {
        access.enter(who, &workspace)?;
        let seen = access.seen(who, &workspace, Act::See);
        let rows: Vec<(String, String)> = db
            .prepare_cached(
                "SELECT id, blob FROM item WHERE workspace = ?1 AND parent IS NULL
                   AND kind = 'collection' AND deleted = 0",
            )?
            .query_map(params![workspace], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut found = vec![];
        for (id, hash) in rows.into_iter().filter(|(id, _)| seen.contains(id)) {
            let name = name_in(db, &blobs, &hash)?;
            found.push(CollectionName { id, name });
        }
        found.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
        Ok(found)
    })
    .await
}

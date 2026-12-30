//! What someone looking after the server wants to know at a glance.

use apivo_access::{Pass, need};
use apivo_wire::{OnlinePerson, Overview, WorkspaceSize};
use axum::http::Method;
use rusqlite::params;

use crate::{
    account::{me::Nothing, member},
    clock::DAY,
    door::{Call, Endpoint, Target, error::Trouble},
};

/// Keys ending this soon are worth replacing now.
const SOON: i64 = 7 * DAY;

pub fn endpoints() -> Vec<Endpoint> {
    vec![Endpoint::key(
        Method::GET,
        "/api/v1/overview",
        Target::Team,
        "The state of the server",
        overview,
    )]
}

async fn overview(call: Call, _: Pass<need::TeamMembers>, _: Nothing) -> Result<Overview, Trouble> {
    let app = call.app.clone();
    let spot = call.spot.clone();
    call.read(move |db, access, who| {
        let pass = spot.pass::<need::TeamMembers>(access, who)?;
        let team = pass.path.team.as_deref().ok_or_else(Trouble::not_found)?;
        let members = member::list(db, access.now)?;
        let count = |wanted: fn(&member::Member) -> bool| {
            members.iter().filter(|one| wanted(one)).count() as i64
        };
        let online = members
            .iter()
            .filter(|one| one.active && app.presence.is_online(&one.id, access.now))
            .map(|one| OnlinePerson {
                id: one.id.clone(),
                name: one.name.clone(),
            })
            .collect();
        let workspaces = db
            .prepare(
                "SELECT w.id, w.name, count(i.id), coalesce(sum(b.size), 0), max(i.changed_at)
                 FROM workspace w
                 LEFT JOIN item i ON i.workspace = w.id AND i.deleted = 0
                 LEFT JOIN blob b ON b.hash = i.blob
                 WHERE w.removed_at IS NULL AND w.team = ?1
                 GROUP BY w.id ORDER BY w.name, w.id",
            )?
            .query_map([team], |r| {
                Ok(WorkspaceSize {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    items: r.get(2)?,
                    bytes: r.get(3)?,
                    changed_at: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let keys_expiring = db.query_row(
            "SELECT count(*) FROM credential WHERE kind = 'key' AND team = ?1
               AND revoked_at IS NULL AND off_at IS NULL AND expires_at > ?2 AND expires_at <= ?3",
            params![team, access.now, access.now + SOON],
            |r| r.get(0),
        )?;
        Ok(Overview {
            version: env!("CARGO_PKG_VERSION").into(),
            running_for: (access.now - app.started_at).max(0),
            people: count(|one| one.active && one.joined),
            invited: count(|one| one.active && !one.joined),
            turned_off: count(|one| !one.active),
            online,
            workspaces,
            keys_expiring,
        })
    })
    .await
}

//! Who can open one workspace, and with which role.

use apivo_access::{Gift, Pass, Refused, need};
use apivo_wire::{WorkspacePeople, WorkspacePerson};
use axum::http::Method;
use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use super::{login::Done, me::Nothing};
use crate::{
    audit,
    door::{Call, Endpoint, Target, error::Trouble},
};

const ROLES: [&str; 3] = ["viewer", "editor", "admin"];

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::key(
            Method::GET,
            "/api/v1/workspaces/{ws}/people",
            Target::Workspace,
            "Who can open a workspace",
            list,
        ),
        Endpoint::key(
            Method::PATCH,
            "/api/v1/workspaces/{ws}/people/{id}",
            Target::Workspace,
            "Give, change or take away a role on a workspace",
            change,
        ),
    ]
}

fn read(db: &Connection, workspace: &str) -> Result<WorkspacePeople, Trouble> {
    let (audience, team_role, team): (String, String, String) = db.query_row(
        "SELECT audience, team_role, team FROM workspace WHERE id = ?1",
        [workspace],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let people = db
        .prepare(
            "SELECT a.id, coalesce(a.login, ''), a.name, a.kind = 'service',
                    coalesce((SELECT g.role FROM role_grant g WHERE g.holder = a.id
                              AND g.scope = 'workspace' AND g.place = ?1
                              ORDER BY g.role = 'admin' DESC, g.role = 'editor' DESC LIMIT 1), ''),
                    EXISTS (SELECT 1 FROM role_grant g WHERE g.holder = a.id
                            AND (g.scope = 'server'
                                 OR g.scope = 'team' AND g.place = ?2 AND g.role = 'teamManager')),
                    (SELECT count(DISTINCT g.root) FROM role_grant g WHERE g.holder = a.id
                       AND g.scope = 'root' AND g.place = ?1)
             FROM account a
             WHERE a.kind IN ('person', 'service') AND a.state = 'active' AND a.team = ?2
             ORDER BY a.kind, a.name, a.id",
        )?
        .query_map(params![workspace, team], |r| {
            Ok(WorkspacePerson {
                id: r.get(0)?,
                login: r.get(1)?,
                name: r.get(2)?,
                service: r.get(3)?,
                role: r.get(4)?,
                everything: r.get(5)?,
                collections: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(WorkspacePeople {
        audience,
        team_role,
        people,
    })
}

async fn list(call: Call, _: Pass<need::Members>, _: Nothing) -> Result<WorkspacePeople, Trouble> {
    let spot = call.spot.clone();
    call.read(move |db, access, who| {
        spot.pass::<need::Members>(access, who)?;
        read(db, &spot.workspace)
    })
    .await
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Change {
    /// `viewer`, `editor`, `admin`, or empty to take the role away.
    role: String,
}

async fn change(call: Call, _: Pass<need::Members>, asked: Change) -> Result<Done, Trouble> {
    call.session_only()?;
    call.confirmed()?;
    if !asked.role.is_empty() && !ROLES.contains(&asked.role.as_str()) {
        return Err(Trouble::invalid_field(
            "role",
            "role must be viewer, editor, admin or empty",
        ));
    }
    let (spot, ip) = (call.spot.clone(), call.ip.to_string());
    call.write(move |tx, access, who| {
        spot.pass::<need::Members>(access, who)?;
        let team: String = tx.db.query_row(
            "SELECT team FROM workspace WHERE id = ?1",
            [&spot.workspace],
            |r| r.get(0),
        )?;
        let name: String = tx
            .db
            .query_row(
                "SELECT name FROM account WHERE id = ?1 AND team = ?2 AND state = 'active'
                   AND kind IN ('person', 'service')",
                params![spot.item, team],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(Trouble::not_found)?;
        tx.db.execute(
            "DELETE FROM role_grant WHERE holder = ?1 AND scope = 'workspace' AND place = ?2",
            params![spot.item, spot.workspace],
        )?;
        let mut takeover = false;
        if !asked.role.is_empty() {
            let gift = Gift {
                holder: &spot.item,
                scope: "workspace",
                place: &spot.workspace,
                root: "",
                role: &asked.role,
                party: None,
            };
            takeover = access.give(who, &gift).map_err(|refused| match refused {
                Refused::Denied(denied) => denied.into(),
                _ => Trouble::forbidden("you cannot give a role with more rights than your own"),
            })?;
        }
        audit::write(
            tx.db,
            tx.now,
            &audit::Entry {
                team: Some(&team),
                actor: Some(&who.account),
                credential: Some(&who.credential),
                ip: Some(&ip),
                act: "workspace.member",
                place: &format!("workspace:{}", spot.workspace),
                detail: json!({ "name": name, "role": asked.role, "takeover": takeover }),
                ..audit::Entry::default()
            },
        )?;
        tx.changed(|c| c.everyone = true);
        Ok(Done {})
    })
    .await
}

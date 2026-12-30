//! Service accounts: what a pipeline signs in as. Their role is given like anyone's, so nobody can
//! make one that reaches further than they may themselves.

use apivo_access::{Access, Caller, Gift, Pass, need};
use apivo_wire::{KeyInfo, NewKey, ServiceAccount};
use axum::http::Method;
use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    LONGEST_NAME, NewAccount, collections, create, is_name, keys, login::Done, me::Nothing,
};
use crate::{
    audit,
    data::{Tx, blob::Blobs},
    door::{Call, Endpoint, Target, error::Trouble},
};

pub fn endpoints() -> Vec<Endpoint> {
    const ALL: &str = "/api/v1/service-accounts";
    const ONE: &str = "/api/v1/service-accounts/{id}";
    const KEYS: &str = "/api/v1/service-accounts/{id}/keys";
    vec![
        Endpoint::key(
            Method::GET,
            ALL,
            Target::Team,
            "List service accounts",
            list,
        ),
        Endpoint::key(
            Method::POST,
            ALL,
            Target::Team,
            "Create a service account",
            add,
        ),
        Endpoint::key(
            Method::PATCH,
            ONE,
            Target::Team,
            "Rename, change the role of, disable or enable a service account",
            change,
        ),
        Endpoint::key(
            Method::DELETE,
            ONE,
            Target::Team,
            "Delete a service account and its keys",
            remove,
        ),
        Endpoint::key(
            Method::GET,
            KEYS,
            Target::Team,
            "List a service account's keys",
            list_keys,
        ),
        Endpoint::key(
            Method::POST,
            KEYS,
            Target::Team,
            "Create a key for a service account",
            add_key,
        ),
    ]
}

#[derive(Deserialize, JsonSchema, Clone)]
struct Role {
    /// `developer` for the whole team, or `viewer`, `editor` or `admin` with `workspace`.
    role: String,
    #[serde(default)]
    workspace: Option<String>,
    /// One collection of the workspace, for `viewer` or `editor`.
    #[serde(default)]
    root: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Add {
    name: String,
    role: String,
    #[serde(default)]
    workspace: Option<String>,
    #[serde(default)]
    root: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Change {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    workspace: Option<String>,
    #[serde(default)]
    root: Option<String>,
    #[serde(default)]
    active: Option<bool>,
}

fn team_of_pass(pass: &Pass<need::Keys>) -> Result<String, Trouble> {
    pass.path.team.clone().ok_or_else(Trouble::not_found)
}

/// Changes take a sign-in session with the password just entered: a leaked CI key must not be able
/// to leave an account of its own behind.
fn sensitive(call: &Call) -> Result<(), Trouble> {
    call.session_only()?;
    call.confirmed()
}

fn named(typed: &str) -> Result<&str, Trouble> {
    let name = typed.trim();
    if !is_name(name) {
        return Err(Trouble::invalid_field(
            "name",
            format!("the name must be 1 to {LONGEST_NAME} characters"),
        ));
    }
    Ok(name)
}

/// True when the account now reaches a workspace whoever gave the role cannot open.
fn assign(
    access: &Access,
    who: &Caller,
    team: &str,
    account: &str,
    given: &Role,
) -> Result<bool, Trouble> {
    let role = given.role.as_str();
    let root = given.root.as_deref();
    let (scope, place) = match (role, &given.workspace) {
        ("developer", None) if root.is_none() => ("team", team),
        ("viewer" | "editor" | "admin", Some(workspace)) if root.is_none() => {
            ("workspace", workspace.as_str())
        }
        ("viewer" | "editor", Some(workspace)) => ("root", workspace.as_str()),
        _ => {
            return Err(Trouble::invalid_field(
                "role",
                "role must be developer, viewer, editor or admin with a workspace, or viewer or \
                 editor with a workspace and a collection",
            ));
        }
    };
    if scope != "team" {
        let is_ours = access
            .db
            .prepare_cached(
                "SELECT 1 FROM workspace WHERE id = ?1 AND team = ?2 AND removed_at IS NULL",
            )?
            .exists([place, team])?;
        if !is_ours {
            return Err(Trouble::not_found());
        }
    }
    if let Some(root) = root {
        let is_collection = access
            .db
            .prepare_cached(
                "SELECT 1 FROM item WHERE workspace = ?1 AND id = ?2 AND parent IS NULL
                   AND kind = 'collection' AND deleted = 0",
            )?
            .exists([place, root])?;
        if !is_collection {
            return Err(Trouble::not_found());
        }
    }
    let gift = Gift {
        holder: account,
        scope,
        place,
        root: root.unwrap_or_default(),
        role,
        party: None,
    };
    access.give(who, &gift).map_err(|refused| match refused {
        apivo_access::Refused::Denied(denied) => denied.into(),
        _ => Trouble::forbidden("you cannot give a role that reaches further than your own"),
    })
}

/// One line per account. A workspace role can be given beside its own from Workspace access; the
/// wider of the two is shown, so no account is listed as reaching less than it does.
fn read(
    db: &Connection,
    blobs: &Blobs,
    team: &str,
    now: i64,
    id: Option<&str>,
) -> Result<Vec<ServiceAccount>, Trouble> {
    let mut query = db.prepare(
        "SELECT a.id, a.name, coalesce(g.role, ''),
                CASE WHEN g.scope IN ('workspace', 'root') THEN g.place END, w.name,
                a.state = 'active', a.created_at,
                (SELECT count(*) FROM credential c WHERE c.account = a.id AND c.kind = 'key'
                   AND c.revoked_at IS NULL AND (c.expires_at IS NULL OR c.expires_at > ?2)),
                (SELECT max(used_at) FROM credential c WHERE c.account = a.id),
                CASE g.scope WHEN 'root' THEN g.root END, i.blob
         FROM account a
         LEFT JOIN role_grant g ON g.id = (SELECT id FROM role_grant WHERE holder = a.id
           ORDER BY scope = 'root', scope = 'workspace', role = 'admin' DESC,
                    role = 'editor' DESC LIMIT 1)
         LEFT JOIN workspace w ON g.scope IN ('workspace', 'root') AND w.id = g.place
         LEFT JOIN item i ON g.scope = 'root' AND i.workspace = g.place AND i.id = g.root
         WHERE a.kind = 'service' AND a.team = ?1 AND a.state != 'removed'
           AND (?3 IS NULL OR a.id = ?3)
         ORDER BY a.name, a.id",
    )?;
    let found: Vec<(ServiceAccount, Option<String>)> = query
        .query_map(params![team, now, id], |r| {
            let account = ServiceAccount {
                id: r.get(0)?,
                name: r.get(1)?,
                role: r.get(2)?,
                workspace: r.get(3)?,
                workspace_name: r.get(4)?,
                active: r.get(5)?,
                created_at: r.get(6)?,
                keys: r.get(7)?,
                used_at: r.get(8)?,
                root: r.get(9)?,
                root_name: None,
            };
            Ok((account, r.get(10)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    found
        .into_iter()
        .map(|(mut account, hash)| {
            if let Some(hash) = hash {
                account.root_name = Some(collections::name_in(db, blobs, &hash)?);
            }
            Ok(account)
        })
        .collect()
}

fn one(
    db: &Connection,
    blobs: &Blobs,
    team: &str,
    now: i64,
    id: &str,
) -> Result<ServiceAccount, Trouble> {
    read(db, blobs, team, now, Some(id))?
        .pop()
        .ok_or_else(Trouble::not_found)
}

fn note(
    tx: &Tx,
    who: &Caller,
    ip: &str,
    team: &str,
    act: &str,
    account: &ServiceAccount,
    more: Value,
) -> Result<(), Trouble> {
    let mut detail = json!({ "name": account.name, "role": account.role });
    if let (Some(into), Some(more)) = (detail.as_object_mut(), more.as_object()) {
        into.extend(more.clone());
    }
    audit::write(
        tx.db,
        tx.now,
        &audit::Entry {
            team: Some(team),
            actor: Some(&who.account),
            credential: Some(&who.credential),
            ip: Some(ip),
            act,
            place: &format!("account:{}", account.id),
            detail,
            ..audit::Entry::default()
        },
    )
}

/// Everything signed in as this account has to look again at whether it may stay.
fn drop_callers(tx: &Tx, account: &str) -> Result<(), Trouble> {
    let ids: Vec<String> = tx
        .db
        .prepare("SELECT id FROM credential WHERE account = ?1 AND revoked_at IS NULL")?
        .query_map([account], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    tx.changed(|c| c.credentials.extend(ids));
    Ok(())
}

async fn list(call: Call, _: Pass<need::Keys>, _: Nothing) -> Result<Vec<ServiceAccount>, Trouble> {
    let (spot, blobs) = (call.spot.clone(), call.app.store.blobs.clone());
    call.read(move |db, access, who| {
        let team = team_of_pass(&spot.pass::<need::Keys>(access, who)?)?;
        read(db, &blobs, &team, access.now, None)
    })
    .await
}

async fn add(call: Call, _: Pass<need::Keys>, asked: Add) -> Result<ServiceAccount, Trouble> {
    sensitive(&call)?;
    let (spot, ip) = (call.spot.clone(), call.ip.to_string());
    let blobs = call.app.store.blobs.clone();
    call.write(move |tx, access, who| {
        let team = team_of_pass(&spot.pass::<need::Keys>(access, who)?)?;
        let new = NewAccount {
            kind: "service",
            team: Some(&team),
            login: None,
            name: named(&asked.name)?,
        };
        let id = create(tx.db, tx.now, &new)?;
        let role = Role {
            role: asked.role,
            workspace: asked.workspace,
            root: asked.root,
        };
        let takeover = assign(access, who, &team, &id, &role)?;
        let made = one(tx.db, &blobs, &team, tx.now, &id)?;
        note(
            tx,
            who,
            &ip,
            &team,
            "service.create",
            &made,
            json!({ "takeover": takeover }),
        )?;
        Ok(made)
    })
    .await
}

async fn change(call: Call, _: Pass<need::Keys>, asked: Change) -> Result<ServiceAccount, Trouble> {
    sensitive(&call)?;
    let (spot, ip) = (call.spot.clone(), call.ip.to_string());
    let blobs = call.app.store.blobs.clone();
    call.write(move |tx, access, who| {
        let team = team_of_pass(&spot.pass::<need::Keys>(access, who)?)?;
        let id = spot.item.as_str();
        one(tx.db, &blobs, &team, tx.now, id)?;
        if let Some(name) = &asked.name {
            tx.db.execute(
                "UPDATE account SET name = ?2 WHERE id = ?1",
                params![id, named(name)?],
            )?;
        }
        let mut more = json!({});
        if let Some(role) = &asked.role {
            tx.db
                .execute("DELETE FROM role_grant WHERE holder = ?1", [id])?;
            let role = Role {
                role: role.clone(),
                workspace: asked.workspace.clone(),
                root: asked.root.clone(),
            };
            more["takeover"] = json!(assign(access, who, &team, id, &role)?);
        }
        if let Some(active) = asked.active {
            // The keys are kept: they stop answering while the account is off.
            let state = if active { "active" } else { "locked" };
            tx.db.execute(
                "UPDATE account SET state = ?2 WHERE id = ?1",
                params![id, state],
            )?;
        }
        if asked.role.is_some() || asked.active == Some(false) {
            drop_callers(tx, id)?;
        }
        let changed = one(tx.db, &blobs, &team, tx.now, id)?;
        more["active"] = json!(changed.active);
        note(tx, who, &ip, &team, "service.change", &changed, more)?;
        Ok(changed)
    })
    .await
}

async fn remove(call: Call, _: Pass<need::Keys>, _: Nothing) -> Result<Done, Trouble> {
    sensitive(&call)?;
    let (spot, ip) = (call.spot.clone(), call.ip.to_string());
    let blobs = call.app.store.blobs.clone();
    call.write(move |tx, access, who| {
        let team = team_of_pass(&spot.pass::<need::Keys>(access, who)?)?;
        let id = spot.item.as_str();
        let gone = one(tx.db, &blobs, &team, tx.now, id)?;
        drop_callers(tx, id)?;
        tx.db.execute(
            "UPDATE credential SET revoked_at = ?2 WHERE account = ?1 AND revoked_at IS NULL",
            params![id, tx.now],
        )?;
        tx.db
            .execute("DELETE FROM role_grant WHERE holder = ?1", [id])?;
        // The row stays, so the audit log can still say who did what.
        tx.db
            .execute("UPDATE account SET state = 'removed' WHERE id = ?1", [id])?;
        note(tx, who, &ip, &team, "service.delete", &gone, json!({}))?;
        Ok(Done {})
    })
    .await
}

/// The service account at `id`, when it belongs to the caller's team.
fn belongs(db: &Connection, team: &str, id: &str) -> Result<(), Trouble> {
    let found: Option<i64> = db
        .query_row(
            "SELECT 1 FROM account WHERE id = ?1 AND kind = 'service' AND team = ?2
               AND state != 'removed'",
            [id, team],
            |r| r.get(0),
        )
        .optional()?;
    found.map(drop).ok_or_else(Trouble::not_found)
}

async fn list_keys(call: Call, _: Pass<need::Keys>, _: Nothing) -> Result<Vec<KeyInfo>, Trouble> {
    let spot = call.spot.clone();
    call.read(move |db, access, who| {
        let team = team_of_pass(&spot.pass::<need::Keys>(access, who)?)?;
        belongs(db, &team, &spot.item)?;
        keys::of_account(db, &spot.item)
    })
    .await
}

/// The same as creating a key with `forService`, with its checks of who may.
async fn add_key(call: Call, _: Pass<need::Keys>, asked: keys::Create) -> Result<NewKey, Trouble> {
    let account = call.spot.item.clone();
    let who = call.read(|_, _, who| Ok(who.clone())).await?;
    keys::create(call, who, asked.for_service(&account)).await
}

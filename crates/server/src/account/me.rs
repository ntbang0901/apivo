//! "Who am I": account, team, roles and the key in use.

use apivo_access::Caller;
use apivo_wire::{AccountInfo, AccountKind, CurrentKey, Me, RoleInfo, TeamInfo};
use axum::http::Method;
use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    door::{Call, Endpoint, error::Trouble},
    ops::disk,
};

#[derive(Deserialize, JsonSchema)]
pub struct Nothing {}

pub fn endpoints() -> Vec<Endpoint> {
    vec![Endpoint::session(
        Method::GET,
        "/api/v1/me",
        "Get the current account",
        me,
    )]
}

async fn me(call: Call, _: Caller, _: Nothing) -> Result<Me, Trouble> {
    let space = call.app.disk.space(&call.app.store.dir);
    let mut me = call
        .read(|db, access, who| read(db, access.now, &who.account, &who.credential))
        .await?;
    me.low_disk = space.is_some_and(|space| space.free < disk::LOW);
    Ok(me)
}

pub fn account_info(db: &Connection, account: &str) -> Result<AccountInfo, Trouble> {
    Ok(db.query_row(
        "SELECT kind, login, name, email FROM account WHERE id = ?1",
        [account],
        |r| {
            let kind = match r.get::<_, String>(0)?.as_str() {
                "service" => AccountKind::Service,
                "robot" => AccountKind::Robot,
                "link" => AccountKind::Link,
                "guest" => AccountKind::Guest,
                _ => AccountKind::Person,
            };
            Ok(AccountInfo {
                id: account.into(),
                kind,
                login: r.get(1)?,
                name: r.get(2)?,
                email: r.get(3)?,
            })
        },
    )?)
}

pub fn read(db: &Connection, now: i64, account: &str, credential: &str) -> Result<Me, Trouble> {
    let team = db
        .query_row(
            "SELECT t.id, t.name FROM account a JOIN team t ON t.id = a.team WHERE a.id = ?1",
            [account],
            |r| {
                Ok(TeamInfo {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            },
        )
        .optional()?;
    let roles = db
        .prepare(
            "SELECT scope, place, root, role FROM role_grant
             WHERE (holder = ?1 OR holder IN (SELECT crowd FROM crowd_member WHERE account = ?1))
               AND (expires_at IS NULL OR expires_at > ?2)
             ORDER BY id",
        )?
        .query_map(params![account, now], |r| {
            Ok(RoleInfo {
                scope: r.get(0)?,
                place: r.get(1)?,
                root: r.get(2)?,
                role: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let badge = super::badge(db, credential)?;
    let mut limits: serde_json::Value = serde_json::from_str(&badge.limits)?;
    // Which key a short-lived token came from is the server's own business.
    if let Some(limits) = limits.as_object_mut() {
        limits.remove("from");
    }
    Ok(Me {
        account: account_info(db, account)?,
        team,
        roles,
        two_factor: super::second_factor::is_on(db, account)?,
        recovery_left: super::second_factor::recovery_left(db, account)?,
        low_disk: false,
        key: CurrentKey {
            id: badge.id,
            kind: badge.kind,
            name: badge.name,
            limits: serde_json::from_value(limits)?,
            expires_at: badge.expires_at,
        },
    })
}

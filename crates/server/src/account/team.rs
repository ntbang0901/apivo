//! The people of the server, managed from the app. The changes themselves are `member`'s, shared
//! with `apivo-server member`; here is only who may ask for them.

use apivo_access::{Pass, need};
use apivo_wire::{Invitation, MemberInfo, Members};
use axum::http::Method;
use rusqlite::{Connection, OptionalExtension};
use schemars::JsonSchema;
use serde::Deserialize;

use super::{
    login::Done,
    me::Nothing,
    member::{self, By, Member, Role},
};
use crate::{
    audit,
    data::Tx,
    door::{Call, Endpoint, Target, error::Trouble},
    invite::Invite,
};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::key(
            Method::GET,
            "/api/v1/members",
            Target::Team,
            "List the people of the server",
            list,
        ),
        Endpoint::key(
            Method::POST,
            "/api/v1/members",
            Target::Team,
            "Add a person",
            add,
        ),
        Endpoint::key(
            Method::PATCH,
            "/api/v1/members/{id}",
            Target::Team,
            "Change a person's role, or turn their account off or on",
            change,
        ),
        Endpoint::key(
            Method::POST,
            "/api/v1/members/{id}/code",
            Target::Team,
            "A new one-time code to choose a password with",
            code,
        ),
    ]
}

/// Higher can manage lower and equal, never the other way round.
fn rank(role: &str) -> u8 {
    match role {
        "owner" => 3,
        "teamManager" => 2,
        "admin" => 1,
        _ => 0,
    }
}

fn role_of(db: &Connection, account: &str) -> Result<u8, Trouble> {
    let role: Option<String> = db
        .query_row(
            "SELECT CASE scope WHEN 'server' THEN 'owner' ELSE role END FROM role_grant
             WHERE holder = ?1 AND (scope = 'server' AND role = 'superAdmin' OR scope = 'team')
             ORDER BY scope = 'server' DESC LIMIT 1",
            [account],
            |r| r.get(0),
        )
        .optional()?;
    Ok(role.map_or(0, |role| rank(&role)))
}

/// Roles someone of rank `mine` may hand out. Only an owner makes a team manager, as only an owner
/// may give any role that reaches the content of the whole team.
fn givable(mine: u8) -> Vec<String> {
    let most = if mine >= 3 { 2 } else { mine.min(1) };
    Role::ALL
        .into_iter()
        .filter(|role| rank(role.stored()) <= most)
        .map(|role| role.stored().to_owned())
        .collect()
}

struct Allowed {
    give: Vec<String>,
    turn_off: bool,
    reset: bool,
}

fn allowed(mine: u8, you: bool, one: &Member) -> Allowed {
    let theirs = rank(&one.role);
    let below = mine >= 1 && theirs <= mine;
    let owner = one.role == "owner";
    Allowed {
        give: match below && !you && !owner && one.active {
            true => givable(mine),
            false => vec![],
        },
        turn_off: below && !you,
        // Whoever holds the code can sign in as this person, so for someone who already has
        // things of their own it takes a person who can read the whole team anyway.
        reset: below && !you && one.active && (!one.joined || mine >= 2),
    }
}

async fn list(call: Call, _: Pass<need::TeamMembers>, _: Nothing) -> Result<Members, Trouble> {
    let app = call.app.clone();
    let spot = call.spot.clone();
    call.read(move |db, access, who| {
        spot.pass::<need::TeamMembers>(access, who)?;
        let mine = role_of(db, &who.account)?;
        let people = member::list(db, access.now)?
            .into_iter()
            .map(|one| {
                let you = one.id == who.account;
                let may = allowed(mine, you, &one);
                MemberInfo {
                    online: one.active && app.presence.is_online(&one.id, access.now),
                    you,
                    can_give: may.give,
                    can_turn_off: may.turn_off,
                    can_reset: may.reset,
                    id: one.id,
                    login: one.login,
                    name: one.name,
                    role: one.role,
                    active: one.active,
                    joined: one.joined,
                    devices: one.devices,
                    seen: one.seen,
                }
            })
            .collect();
        Ok(Members {
            people,
            can_add: givable(mine),
        })
    })
    .await
}

/// Changes to accounts take a sign-in session with the password just entered: a leaked CI key must
/// not be able to leave an account of its own behind.
fn sensitive(call: &Call) -> Result<(), Trouble> {
    call.session_only()?;
    call.confirmed()
}

fn role_named(name: &str) -> Result<Role, Trouble> {
    Role::ALL
        .into_iter()
        .find(|role| role.stored() == name)
        .ok_or_else(|| {
            Trouble::invalid_field("role", "role must be developer, admin or teamManager")
        })
}

fn may_give(mine: u8, role: Role) -> Result<(), Trouble> {
    match givable(mine).iter().any(|one| one == role.stored()) {
        true => Ok(()),
        false => Err(Trouble::forbidden(
            "you cannot give that role; ask an owner of the server",
        )),
    }
}

fn invitation(tx: &Tx, link: String, login: &str) -> Result<Invitation, Trouble> {
    let found = member::find(tx.db, login)?;
    let (code, life) = member::code(tx.db, tx.now, &found)?;
    Ok(Invitation {
        login: found.login,
        link,
        code,
        expires_at: tx.now + life,
    })
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Add {
    login: String,
    #[serde(default)]
    name: Option<String>,
    role: String,
}

async fn add(call: Call, _: Pass<need::TeamMembers>, asked: Add) -> Result<Invitation, Trouble> {
    sensitive(&call)?;
    let link = Invite::of(&call.app.store.dir, &call.app.config)?.link;
    let (spot, ip) = (call.spot.clone(), call.ip.to_string());
    call.write(move |tx, access, who| {
        spot.pass::<need::TeamMembers>(access, who)?;
        let role = role_named(&asked.role)?;
        may_give(role_of(tx.db, &who.account)?, role)?;
        let by = By {
            account: Some(&who.account),
            credential: Some(&who.credential),
            ip: Some(&ip),
        };
        member::add(tx.db, tx.now, by, &asked.login, asked.name.as_deref(), role)?;
        invitation(tx, link, &asked.login)
    })
    .await
}

/// The person at `id`, with what the caller may do to them.
fn person(
    db: &Connection,
    now: i64,
    caller: &str,
    id: &str,
) -> Result<(Member, u8, Allowed), Trouble> {
    let one = member::list(db, now)?
        .into_iter()
        .find(|one| one.id == id)
        .ok_or_else(Trouble::not_found)?;
    let mine = role_of(db, caller)?;
    let may = allowed(mine, one.id == caller, &one);
    Ok((one, mine, may))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Change {
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    active: Option<bool>,
}

fn refused() -> Trouble {
    Trouble::forbidden("you cannot change this account; ask an owner of the server")
}

async fn change(call: Call, _: Pass<need::TeamMembers>, asked: Change) -> Result<Done, Trouble> {
    sensitive(&call)?;
    let (spot, ip) = (call.spot.clone(), call.ip.to_string());
    call.write(move |tx, access, who| {
        spot.pass::<need::TeamMembers>(access, who)?;
        let (one, mine, may) = person(tx.db, tx.now, &who.account, &spot.item)?;
        let by = By {
            account: Some(&who.account),
            credential: Some(&who.credential),
            ip: Some(&ip),
        };
        if let Some(role) = &asked.role {
            let role = role_named(role)?;
            if may.give.is_empty() {
                return Err(refused());
            }
            may_give(mine, role)?;
            member::set_role(tx.db, tx.now, by, &one.login, role)?;
            tx.changed(|c| {
                c.accounts.insert(one.id.clone());
            });
        }
        if let Some(active) = asked.active {
            if !may.turn_off {
                return Err(refused());
            }
            if active {
                member::turn_on(tx.db, tx.now, by, &one.login)?;
            } else {
                let (_, revoked) = member::turn_off(tx.db, tx.now, by, &one.login)?;
                tx.changed(|c| c.credentials.extend(revoked));
            }
        }
        Ok(Done {})
    })
    .await
}

async fn code(call: Call, _: Pass<need::TeamMembers>, _: Nothing) -> Result<Invitation, Trouble> {
    sensitive(&call)?;
    let link = Invite::of(&call.app.store.dir, &call.app.config)?.link;
    let (spot, ip) = (call.spot.clone(), call.ip.to_string());
    call.write(move |tx, access, who| {
        spot.pass::<need::TeamMembers>(access, who)?;
        let (one, _, may) = person(tx.db, tx.now, &who.account, &spot.item)?;
        if !may.reset {
            return Err(refused());
        }
        audit::write(
            tx.db,
            tx.now,
            &audit::Entry {
                team: super::team_of(tx.db, &one.id)?.as_deref(),
                actor: Some(&who.account),
                credential: Some(&who.credential),
                ip: Some(&ip),
                act: "member.code",
                place: &format!("account:{}", one.id),
                detail: serde_json::json!({ "name": one.login }),
                ..audit::Entry::default()
            },
        )?;
        invitation(tx, link, &one.login)
    })
    .await
}

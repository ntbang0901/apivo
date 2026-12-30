//! The people on the server besides its owner. Used by `apivo-server member`; a route for the app
//! has to come through these same functions, so both follow one set of rules.

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use super::{NewAccount, create, is_name, login, new_login, normal_login};
use crate::{audit, clock::DAY, door::error::Trouble};

/// The team roles of `apivo-access` that make sense to hand out on a single-team server. The other
/// team roles grant nothing on a server without partners, public items or billing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Developer,
    Admin,
    TeamManager,
}

impl Role {
    pub const ALL: [Self; 3] = [Self::Developer, Self::Admin, Self::TeamManager];

    /// As stored in `role_grant`.
    pub fn stored(self) -> &'static str {
        match self {
            Self::Developer => "developer",
            Self::Admin => "admin",
            Self::TeamManager => "teamManager",
        }
    }

    /// As typed on the command line.
    pub fn typed(self) -> &'static str {
        match self {
            Self::TeamManager => "team-manager",
            other => other.stored(),
        }
    }
}

pub struct Found {
    pub id: String,
    pub login: String,
    pub owner: bool,
    pub active: bool,
    /// Has chosen a password, so has joined.
    pub joined: bool,
}

/// Who is making a change, for the audit log. Empty for the command line on the server's machine,
/// which has no account.
#[derive(Clone, Copy, Debug, Default)]
pub struct By<'a> {
    pub account: Option<&'a str>,
    pub credential: Option<&'a str>,
    pub ip: Option<&'a str>,
}

pub struct Member {
    pub id: String,
    pub login: String,
    pub name: String,
    /// `owner`, a team role, or empty.
    pub role: String,
    pub active: bool,
    pub joined: bool,
    /// Live sign-ins.
    pub devices: i64,
    /// Milliseconds since 1970 of the latest call with any of their keys.
    pub seen: Option<i64>,
}

const OWNER: &str = "EXISTS (SELECT 1 FROM role_grant g WHERE g.holder = a.id
                             AND g.scope = 'server' AND g.role = 'superAdmin')";
const JOINED: &str = "EXISTS (SELECT 1 FROM password p WHERE p.account = a.id)";

/// The team everyone on this server belongs to: the one `setup` made.
fn team(db: &Connection) -> Result<String, Trouble> {
    Ok(db.query_row(
        &format!(
            "SELECT a.team FROM account a WHERE a.team IS NOT NULL AND {OWNER}
             ORDER BY a.created_at, a.id LIMIT 1"
        ),
        [],
        |r| r.get(0),
    )?)
}

pub fn find(db: &Connection, name: &str) -> Result<Found, Trouble> {
    let login = normal_login(name);
    let sql = format!(
        "SELECT a.id, {OWNER}, a.state = 'active', {JOINED} FROM account a
         WHERE a.login = ?1 AND a.kind = 'person'"
    );
    db.query_row(&sql, [&login], |r| {
        Ok(Found {
            id: r.get(0)?,
            login: login.clone(),
            owner: r.get(1)?,
            active: r.get(2)?,
            joined: r.get(3)?,
        })
    })
    .optional()?
    .ok_or_else(|| Trouble::invalid(format!("there is no account named {login}")))
}

fn note(
    db: &Connection,
    now: i64,
    by: By,
    account: &str,
    act: &str,
    detail: serde_json::Value,
) -> Result<(), Trouble> {
    let team = team(db)?;
    audit::write(
        db,
        now,
        &audit::Entry {
            team: Some(&team),
            actor: by.account,
            credential: by.credential,
            ip: by.ip,
            act,
            place: &format!("account:{account}"),
            detail,
            ..audit::Entry::default()
        },
    )
}

fn grant(db: &Connection, now: i64, account: &str, role: Role) -> Result<(), Trouble> {
    let team = team(db)?;
    db.execute(
        "DELETE FROM role_grant WHERE holder = ?1 AND scope = 'team' AND place = ?2",
        params![account, team],
    )?;
    db.execute(
        "INSERT INTO role_grant (holder, scope, place, role, owner, at)
         VALUES (?1, 'team', ?2, ?3, ?1, ?4)",
        params![account, team, role.stored(), now],
    )?;
    Ok(())
}

/// Creates the account without a password. [`login::issue_code`] gives the one-time code its
/// owner chooses one with. Returns the account ID.
pub fn add(
    db: &Connection,
    now: i64,
    by: By,
    name: &str,
    shown: Option<&str>,
    role: Role,
) -> Result<String, Trouble> {
    let login = new_login(name)?;
    let shown = shown.map(str::trim).filter(|shown| !shown.is_empty());
    let shown = shown.unwrap_or_else(|| name.trim());
    if !is_name(shown) {
        return Err(Trouble::invalid("the name must be 1 to 100 characters"));
    }
    let taken: Option<bool> = db
        .query_row(
            "SELECT state = 'active' FROM account WHERE login = ?1",
            [&login],
            |r| r.get(0),
        )
        .optional()?;
    match taken {
        Some(true) => {
            return Err(Trouble::conflict(&format!(
                "there is already an account named {login}; login names ignore letter case"
            )));
        }
        Some(false) => {
            return Err(Trouble::conflict(&format!(
                "there is already an account named {login} (login names ignore letter case), \
                    turned off; turn it back on with member on"
            )));
        }
        None => {}
    }
    let team = team(db)?;
    let new = NewAccount {
        kind: "person",
        team: Some(&team),
        login: Some(&login),
        name: shown,
    };
    let id = create(db, now, &new)?;
    grant(db, now, &id, role)?;
    note(
        db,
        now,
        by,
        &id,
        "member.add",
        json!({ "role": role.stored() }),
    )?;
    Ok(id)
}

pub fn list(db: &Connection, now: i64) -> Result<Vec<Member>, Trouble> {
    let sql = format!(
        "SELECT a.login, a.name,
                CASE WHEN {OWNER} THEN 'owner' ELSE coalesce((SELECT g.role FROM role_grant g
                     WHERE g.holder = a.id AND g.scope = 'team' LIMIT 1), '') END,
                a.state = 'active', {JOINED},
                (SELECT count(*) FROM credential c WHERE c.account = a.id AND c.kind = 'session'
                     AND c.revoked_at IS NULL AND (c.expires_at IS NULL OR c.expires_at > ?1)),
                -- A session not used yet still says when its owner last signed in.
                (SELECT max(coalesce(c.used_at, iif(c.kind = 'session', c.created_at, NULL)))
                     FROM credential c WHERE c.account = a.id),
                a.id
         FROM account a WHERE a.kind = 'person' AND a.state != 'removed'
         ORDER BY a.created_at, a.login"
    );
    let members = db
        .prepare(&sql)?
        .query_map([now], |r| {
            Ok(Member {
                login: r.get(0)?,
                name: r.get(1)?,
                role: r.get(2)?,
                active: r.get(3)?,
                joined: r.get(4)?,
                devices: r.get(5)?,
                seen: r.get(6)?,
                id: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(members)
}

/// An owner already has every right, so a team role on one would only look like a change.
pub fn set_role(
    db: &Connection,
    now: i64,
    by: By,
    name: &str,
    role: Role,
) -> Result<Found, Trouble> {
    let found = find(db, name)?;
    if found.owner {
        return Err(Trouble::conflict(&format!(
            "{} is an owner of this server and already has every right; an owner's role cannot \
                be changed",
            found.login
        )));
    }
    grant(db, now, &found.id, role)?;
    let detail = json!({ "role": role.stored() });
    note(db, now, by, &found.id, "member.role", detail)?;
    Ok(found)
}

/// Locks the account and revokes every key it holds, of any kind. Returns the account as it was and
/// the keys revoked.
pub fn turn_off(
    db: &Connection,
    now: i64,
    by: By,
    name: &str,
) -> Result<(Found, Vec<String>), Trouble> {
    let found = find(db, name)?;
    let others: i64 = db.query_row(
        &format!(
            "SELECT count(*) FROM account a WHERE a.state = 'active' AND a.id != ?1 AND {OWNER}"
        ),
        [&found.id],
        |r| r.get(0),
    )?;
    if found.owner && others == 0 {
        return Err(Trouble::conflict(&format!(
            "{} is the only owner of this server and cannot be turned off",
            found.login
        )));
    }
    db.execute(
        "UPDATE account SET state = 'locked' WHERE id = ?1",
        [&found.id],
    )?;
    let revoked = db
        .prepare(
            "UPDATE credential SET revoked_at = ?1 WHERE account = ?2 AND revoked_at IS NULL
             RETURNING id",
        )?
        .query_map(params![now, found.id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if found.active {
        note(db, now, by, &found.id, "member.off", json!({}))?;
    }
    Ok((found, revoked))
}

/// Lets the account sign in again. Keys revoked earlier stay revoked. Returns the account as it was.
pub fn turn_on(db: &Connection, now: i64, by: By, name: &str) -> Result<Found, Trouble> {
    let found = find(db, name)?;
    db.execute(
        "UPDATE account SET state = 'active' WHERE id = ?1 AND state = 'locked'",
        [&found.id],
    )?;
    if !found.active {
        note(db, now, by, &found.id, "member.on", json!({}))?;
    }
    Ok(found)
}

/// How long the one-time code of someone who has not joined yet works.
const JOIN_LIFE: i64 = 7 * DAY;
/// And that of someone who forgot their password.
const RESET_LIFE: i64 = 60 * 60 * 1000;

/// A one-time code to choose a password with, and how long it works.
pub fn code(db: &Connection, now: i64, member: &Found) -> Result<(String, i64), Trouble> {
    let life = match member.joined {
        true => RESET_LIFE,
        false => JOIN_LIFE,
    };
    Ok((login::issue_code(db, now, &member.id, life)?, life))
}

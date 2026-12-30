//! Accounts and the keys used to call. The raw token is never stored, only its SHA-256.

pub mod attempts;
mod collections;
mod email;
mod keys;
pub mod login;
pub(crate) mod me;
pub mod member;
pub mod password;
mod policy;
pub mod second_factor;
mod service;
pub mod session;
mod short;
mod team;
mod workspace_people;

use apivo_access::{Access, Caller};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};

use crate::{
    door::{Endpoint, error::Trouble},
    random,
};

pub fn endpoints() -> Vec<Endpoint> {
    [
        collections::endpoints(),
        login::endpoints(),
        email::endpoints(),
        second_factor::endpoints(),
        session::endpoints(),
        me::endpoints(),
        keys::endpoints(),
        policy::endpoints(),
        team::endpoints(),
        workspace_people::endpoints(),
        service::endpoints(),
        short::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub fn token_hash(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

/// Login names ignore letter case and the way accents were typed.
pub fn normal_login(login: &str) -> String {
    password::normal(login).trim().to_lowercase()
}

pub const LONGEST_NAME: usize = 100;

/// Whether an account can carry this as its login or shown name.
pub fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().count() <= LONGEST_NAME && !text.chars().any(char::is_control)
}

/// The login name of a new account.
pub fn new_login(typed: &str) -> Result<String, Trouble> {
    let login = normal_login(typed);
    match is_name(&login) {
        true => Ok(login),
        false => Err(Trouble::invalid(
            "the login name must be 1 to 100 characters",
        )),
    }
}

pub struct NewAccount<'a> {
    /// `person`, `service`, `robot`, `link` or `guest`.
    pub kind: &'a str,
    pub team: Option<&'a str>,
    pub login: Option<&'a str>,
    pub name: &'a str,
}

pub fn create(db: &Connection, now: i64, account: &NewAccount) -> Result<String, Trouble> {
    let id = random::hex_id::<12>()?;
    db.execute(
        "INSERT INTO account (id, kind, team, login, name, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, account.kind, account.team, account.login, account.name, now],
    )?;
    Ok(id)
}

pub struct NewCredential<'a> {
    pub account: &'a str,
    /// `session`, `key`, `short` or `reset`.
    pub kind: &'a str,
    pub name: &'a str,
    pub client: Option<&'a str>,
    /// `KeyLimits` as JSON.
    pub limits: &'a str,
    pub expires_at: Option<i64>,
}

/// ID and token of a key just issued. The token only exists in this answer.
pub struct Issued {
    pub id: String,
    pub token: String,
}

pub fn issue(db: &Connection, now: i64, new: &NewCredential) -> Result<Issued, Trouble> {
    let prefix = match new.kind {
        "session" => "s1s_",
        "reset" => "s1p_",
        "short" => "s1t_",
        _ => "s1k_",
    };
    let token = random::token(prefix)?;
    let id = random::hex_id::<12>()?;
    let hint: String = token.chars().skip(token.chars().count() - 4).collect();
    db.execute(
        "INSERT INTO credential (id, account, kind, name, client, team, owner, hash, hint, limits,
                                 created_at, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5, (SELECT team FROM account WHERE id = ?2), ?2, ?6, ?7, ?8, ?9, ?10)",
        params![
            id,
            new.account,
            new.kind,
            new.name,
            new.client,
            token_hash(&token),
            hint,
            new.limits,
            now,
            new.expires_at
        ],
    )?;
    Ok(Issued { id, token })
}

/// Revokes every live key of the given `kinds` of an account, except `keep`. Returns the IDs
/// revoked.
pub fn revoke_all(
    db: &Connection,
    now: i64,
    account: &str,
    kinds: &[&str],
    keep: Option<&str>,
) -> Result<Vec<String>, Trouble> {
    let mut revoked = vec![];
    for kind in kinds {
        let mut query = db.prepare_cached(
            "UPDATE credential SET revoked_at = ?1
             WHERE account = ?2 AND kind = ?3 AND revoked_at IS NULL AND id IS NOT ?4
             RETURNING id",
        )?;
        let ids = query.query_map(params![now, account, kind, keep], |row| row.get(0))?;
        for id in ids {
            revoked.push(id?);
        }
    }
    Ok(revoked)
}

/// The key making the call.
#[derive(Clone, Debug)]
pub struct Badge {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub limits: String,
    pub created_at: i64,
    pub fresh_at: Option<i64>,
    pub used_at: Option<i64>,
    pub expires_at: Option<i64>,
}

/// Entering the password stays valid this long.
const FRESH: i64 = 10 * 60 * 1000;

impl Badge {
    pub fn is_fresh(&self, now: i64) -> bool {
        self.fresh_at.is_some_and(|at| now - at < FRESH)
    }
}

pub fn badge(db: &Connection, credential: &str) -> Result<Badge, Trouble> {
    let mut query = db.prepare_cached(
        "SELECT kind, name, limits, created_at, fresh_at, used_at, expires_at FROM credential WHERE id = ?1",
    )?;
    Ok(query.query_row([credential], |r| {
        Ok(Badge {
            id: credential.into(),
            kind: r.get(0)?,
            name: r.get(1)?,
            limits: r.get(2)?,
            created_at: r.get(3)?,
            fresh_at: r.get(4)?,
            used_at: r.get(5)?,
            expires_at: r.get(6)?,
        })
    })?)
}

pub fn team_of(db: &Connection, account: &str) -> Result<Option<String>, Trouble> {
    let team: Option<Option<String>> = db
        .prepare_cached("SELECT team FROM account WHERE id = ?1")?
        .query_row([account], |r| r.get(0))
        .optional()?;
    Ok(team.flatten())
}

/// Names of a few people who can grant the right: admins of the workspace or team in question
/// (leave the irrelevant one empty), then the server's owner. In a partner workspace only people
/// whose names the asker may know are listed.
pub fn who_can_grant(
    access: &Access,
    workspace: &str,
    team: &str,
    asker: &Caller,
) -> Result<Vec<String>, Trouble> {
    let partner = access
        .db
        .prepare_cached("SELECT 1 FROM workspace WHERE id = ?1 AND kind = 'partner'")?
        .exists([workspace])?;
    let visible = match partner {
        true => Some(access.people(asker, workspace).unwrap_or_default()),
        false => None,
    };
    let mut query = access.db.prepare_cached(
        "SELECT a.id, a.name FROM role_grant g JOIN account a ON a.id = g.holder
         WHERE a.state = 'active'
           AND ((g.scope = 'workspace' AND g.place = ?1 AND g.role = 'admin')
                OR (g.scope = 'team' AND g.place = ?2 AND g.role IN ('admin', 'teamManager'))
                OR g.scope = 'server')
         GROUP BY a.id ORDER BY min(g.scope = 'server'), a.name",
    )?;
    let rows: Vec<(String, String)> = query
        .query_map([workspace, team], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter(|(id, _)| visible.as_ref().is_none_or(|seen| seen.contains(id)))
        .map(|(_, name)| name)
        .take(5)
        .collect())
}

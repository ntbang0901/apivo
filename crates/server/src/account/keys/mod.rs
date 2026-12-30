//! API keys. What a key can really do is always the intersection of its creator's rights at the
//! time of the call and the key's limits, so when the creator loses a right the key loses it too.

use apivo_access::Caller;
use apivo_wire::KeyInfo;
use axum::http::Method;
use rusqlite::params;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

mod issue;
mod revoke;
mod rules;

use issue::rotate;
pub(super) use issue::{Create, create};
use revoke::{revoke_many, revoke_one};
use rules::{COLUMNS, Stored, find, keeper, manages_team, name_of, stored, within};

use super::me::Nothing;
use crate::{
    audit,
    data::Tx,
    door::{Call, Endpoint, error::Trouble},
};

pub(super) const LONGEST_DAYS: i64 = 100 * 365;

#[derive(Deserialize, JsonSchema)]
pub struct Filter {
    /// `mine` (default) or `team`.
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    q: Option<String>,
    /// `active`, `off`, `expired` or `revoked`.
    #[serde(default)]
    state: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Patch {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    off: Option<bool>,
}

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::session(Method::POST, "/api/v1/keys", "Create an API key", create),
        Endpoint::session(Method::GET, "/api/v1/keys", "List API keys", list),
        Endpoint::session(
            Method::POST,
            "/api/v1/keys/revoke",
            "Revoke several keys",
            revoke_many,
        ),
        Endpoint::session(Method::GET, "/api/v1/keys/{id}", "Get a key", read_one),
        Endpoint::session(
            Method::PATCH,
            "/api/v1/keys/{id}",
            "Rename, disable or enable a key",
            patch,
        ),
        Endpoint::session(
            Method::POST,
            "/api/v1/keys/{id}/rotate",
            "Rotate a key's token",
            rotate,
        ),
        Endpoint::session(
            Method::DELETE,
            "/api/v1/keys/{id}",
            "Revoke a key",
            revoke_one,
        ),
    ]
}

/// The keys of one account, newest first. The caller has checked who may see them.
pub(super) fn of_account(
    db: &rusqlite::Connection,
    account: &str,
) -> Result<Vec<KeyInfo>, Trouble> {
    let sql = format!(
        "SELECT {COLUMNS} FROM credential c JOIN account a ON a.id = c.account
         WHERE c.kind = 'key' AND c.account = ?1 ORDER BY c.created_at DESC, c.id"
    );
    let rows: Vec<Stored> = db
        .prepare(&sql)?
        .query_map([account], stored)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows.into_iter().map(|row| row.info).collect())
}

const STATES: [&str; 4] = ["active", "off", "expired", "revoked"];

fn state_of(key: &KeyInfo, now: i64) -> &'static str {
    if key.revoked_at.is_some() {
        "revoked"
    } else if key.expires_at.is_some_and(|until| until <= now) {
        "expired"
    } else if key.off {
        "off"
    } else {
        "active"
    }
}

fn note(
    tx: &Tx,
    who: &Caller,
    ip: &str,
    act: &str,
    key: &KeyInfo,
    team: Option<&str>,
    takeover: Option<bool>,
) -> Result<(), Trouble> {
    let mut detail = json!({ "name": key.name, "account": key.account_name, "limits": key.limits });
    if let Some(takeover) = takeover {
        detail["takeover"] = json!(takeover);
    }
    audit::write(
        tx.db,
        tx.now,
        &audit::Entry {
            team,
            actor: Some(&who.account),
            credential: Some(&who.credential),
            ip: Some(ip),
            act,
            place: &format!("key:{}", key.id),
            detail,
            ..audit::Entry::default()
        },
    )
}

async fn list(call: Call, who: Caller, asked: Filter) -> Result<Vec<KeyInfo>, Trouble> {
    let keeper = keeper(&call, &who)?;
    call.read(move |db, access, who| {
        let team = super::team_of(db, &who.account)?;
        let whole = match asked.scope.as_deref() {
            None | Some("mine") => false,
            Some("team") => {
                if keeper.is_key || !manages_team(access, who, team.as_deref())? {
                    return Err(Trouble::forbidden("you do not manage the team's keys"));
                }
                true
            }
            Some(_) => {
                return Err(Trouble::invalid_field(
                    "scope",
                    "scope must be mine or team",
                ));
            }
        };
        let sql = format!(
            "SELECT {COLUMNS} FROM credential c JOIN account a ON a.id = c.account
             WHERE c.kind = 'key' AND CASE WHEN ?1 THEN c.team = ?2 ELSE c.account = ?3 END
             ORDER BY c.created_at DESC, c.id"
        );
        let rows: Vec<Stored> = db
            .prepare(&sql)?
            .query_map(params![whole, team, who.account], stored)?
            .collect::<rusqlite::Result<_>>()?;
        let state = asked.state.as_deref();
        if state.is_some_and(|state| !STATES.contains(&state)) {
            return Err(Trouble::invalid_field(
                "state",
                "state must be active, off, expired or revoked",
            ));
        }
        let wanted = asked.q.as_deref().unwrap_or_default().to_lowercase();
        let keys = rows.into_iter().map(|row| row.info).filter(|key| {
            state.is_none_or(|state| state == state_of(key, access.now))
                && (key.name.to_lowercase().contains(&wanted)
                    || key.account_name.to_lowercase().contains(&wanted))
        });
        Ok(keys.collect())
    })
    .await
}

async fn read_one(call: Call, who: Caller, _: Nothing) -> Result<KeyInfo, Trouble> {
    let keeper = keeper(&call, &who)?;
    let id = call.spot.item.clone();
    call.read(move |db, access, who| Ok(find(db, access, who, &keeper, &id)?.info))
        .await
}

async fn patch(call: Call, who: Caller, asked: Patch) -> Result<KeyInfo, Trouble> {
    let keeper = keeper(&call, &who)?;
    let (id, ip) = (call.spot.item.clone(), call.ip.to_string());
    let confirmed = call.confirmed().is_ok();
    call.write(move |tx, access, who| {
        let found = find(tx.db, access, who, &keeper, &id)?;
        // Touching someone else's key is a sensitive act.
        if found.info.account != who.account && !confirmed {
            return Err(Trouble::confirm("password"));
        }
        if asked.off == Some(false) {
            if ["expired", "revoked"].contains(&state_of(&found.info, tx.now)) {
                return Err(Trouble::conflict(
                    "a revoked or expired key cannot be re-enabled; create a new one",
                ));
            }
            within(&keeper, &found.info.limits, found.info.expires_at)?;
        }
        let name = asked.name.as_deref().map(name_of).transpose()?;
        tx.db.execute(
            "UPDATE credential SET name = coalesce(?2, name),
                 off_at = CASE ?3 WHEN 1 THEN ?4 WHEN 0 THEN NULL ELSE off_at END
             WHERE id = ?1",
            params![id, name, asked.off, tx.now],
        )?;
        if asked.off == Some(true) {
            let id = id.clone();
            tx.changed(|c| {
                c.credentials.insert(id);
            });
        }
        let key = find(tx.db, access, who, &keeper, &id)?.info;
        note(
            tx,
            who,
            &ip,
            "key.change",
            &key,
            found.team.as_deref(),
            None,
        )?;
        Ok(key)
    })
    .await
}

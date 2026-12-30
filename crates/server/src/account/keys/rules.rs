//! Who manages which key: you only see your own keys or those of a team you look after, and a key
//! never creates a key wider than itself.

use apivo_access::{Access, Caller, Limits, On, narrower, need};
use apivo_wire::{KeyInfo, KeyLimits};
use rusqlite::{Connection, OptionalExtension, Row};

use crate::door::{Call, error::Trouble};

/// Who is managing keys: a session, or a key allowed to manage its owner's keys.
pub(super) struct Keeper {
    pub limits: Limits,
    /// An API key standing in for a session can only touch keys narrower than itself.
    pub is_key: bool,
    pub expires_at: Option<i64>,
}

pub(super) fn keeper(call: &Call, who: &Caller) -> Result<Keeper, Trouble> {
    let badge = call.badge.as_ref().ok_or_else(Trouble::unauthorized)?;
    let is_key = badge.kind != "session";
    if is_key && !who.limits.keys {
        return Err(Trouble::forbidden("this key may not manage other keys"));
    }
    Ok(Keeper {
        limits: who.limits.clone(),
        is_key,
        expires_at: badge.expires_at,
    })
}

fn limits_of(limits: &KeyLimits) -> Limits {
    Limits {
        acts: limits.acts.clone(),
        workspace: limits.workspace.clone(),
        root: limits.root.clone(),
        keys: limits.keys,
        from: None,
    }
}

pub(super) fn manages_team(
    access: &Access,
    who: &Caller,
    team: Option<&str>,
) -> Result<bool, Trouble> {
    let Some(team) = team else {
        return Ok(false);
    };
    match access.check::<need::Keys>(who, On::Team(team)) {
        Ok(_) => Ok(true),
        Err(apivo_access::Denied::Broken(error)) => Err(Trouble::Internal(error)),
        Err(_) => Ok(false),
    }
}

/// One key row with its owner.
pub(super) struct Stored {
    pub info: KeyInfo,
    pub team: Option<String>,
    pub service: bool,
}

pub(super) const COLUMNS: &str =
    "c.id, c.name, c.account, a.name, c.hint, c.limits, c.created_at, c.used_at,
    c.used_ip, c.expires_at, c.off_at IS NOT NULL, c.revoked_at, c.team, a.kind = 'service'";

pub(super) fn stored(r: &Row) -> rusqlite::Result<Stored> {
    let limits: String = r.get(5)?;
    Ok(Stored {
        info: KeyInfo {
            id: r.get(0)?,
            name: r.get(1)?,
            account: r.get(2)?,
            account_name: r.get(3)?,
            hint: r.get(4)?,
            limits: serde_json::from_str(&limits).unwrap_or_default(),
            created_at: r.get(6)?,
            used_at: r.get(7)?,
            used_ip: r.get(8)?,
            expires_at: r.get(9)?,
            off: r.get(10)?,
            revoked_at: r.get(11)?,
        },
        team: r.get(12)?,
        service: r.get(13)?,
    })
}

/// Keys the caller may see: their own, or those of a team they manage. The rest might as well not
/// exist.
pub(super) fn find(
    db: &Connection,
    access: &Access,
    who: &Caller,
    keeper: &Keeper,
    id: &str,
) -> Result<Stored, Trouble> {
    let found = db
        .query_row(
            &format!(
                "SELECT {COLUMNS} FROM credential c JOIN account a ON a.id = c.account
                 WHERE c.id = ?1 AND c.kind = 'key'"
            ),
            [id],
            stored,
        )
        .optional()?
        .ok_or_else(Trouble::not_found)?;
    let own = found.info.account == who.account;
    if own || (!keeper.is_key && manages_team(access, who, found.team.as_deref())?) {
        return Ok(found);
    }
    Err(Trouble::not_found())
}

/// Whether a key of this service account reads a workspace its maker cannot: whoever looks after a
/// team's accounts may make one, but the audit log has to show it.
pub(super) fn opens_more(access: &Access, who: &Caller, service: &str) -> Result<bool, Trouble> {
    let places: Vec<(String, String)> = access
        .db
        .prepare_cached(
            "SELECT DISTINCT g.place, g.root FROM role_grant g JOIN workspace w ON w.id = g.place
             WHERE g.holder = ?1 AND g.scope IN ('workspace', 'root') AND w.removed_at IS NULL",
        )?
        .query_map([service], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (workspace, root) in &places {
        let on = match root.as_str() {
            "" => On::Workspace(workspace),
            root => On::Item(workspace, root),
        };
        match access.check::<need::Read>(who, on) {
            Ok(_) => {}
            Err(apivo_access::Denied::Broken(error)) => return Err(Trouble::Internal(error)),
            Err(_) => return Ok(true),
        }
    }
    Ok(false)
}

/// A key standing in for a session can only create, rotate or re-enable keys no wider and no
/// longer-lived than itself.
pub(super) fn within(
    keeper: &Keeper,
    child: &KeyLimits,
    expires_at: Option<i64>,
) -> Result<(), Trouble> {
    if !keeper.is_key {
        return Ok(());
    }
    let outlives = match (keeper.expires_at, expires_at) {
        (Some(parent), Some(child)) => child > parent,
        (Some(_), None) => true,
        (None, _) => false,
    };
    if child.keys || outlives || !narrower(&limits_of(child), &keeper.limits) {
        return Err(Trouble::forbidden(
            "this key can only manage keys that are narrower, expire no later and cannot manage \
                other keys",
        ));
    }
    Ok(())
}

/// Team rules for keys: forbidden entirely, or a longest lifetime in days.
pub(super) fn team_rule(db: &Connection, team: Option<&str>) -> Result<Option<i64>, Trouble> {
    let Some(team) = team else {
        return Ok(None);
    };
    let text: String = db.query_row("SELECT policy FROM team WHERE id = ?1", [team], |r| {
        r.get(0)
    })?;
    let policy: serde_json::Value = serde_json::from_str(&text)?;
    if policy["noKeys"].as_bool() == Some(true) {
        return Err(Trouble::forbidden("the team does not allow API keys"));
    }
    Ok(policy["keyMaxDays"].as_i64())
}

pub(super) fn name_of(name: &str) -> Result<&str, Trouble> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 200 {
        return Err(Trouble::invalid_field(
            "name",
            "a key name must be 1 to 200 characters",
        ));
    }
    Ok(name)
}

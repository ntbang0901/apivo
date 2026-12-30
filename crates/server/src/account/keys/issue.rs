//! Creating a key and rotating the token of an existing one.

use apivo_access::Caller;
use apivo_wire::{KeyLimits, NewKey};
use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer};

use super::{
    LONGEST_DAYS, note,
    rules::{COLUMNS, find, keeper, manages_team, name_of, opens_more, stored, team_rule, within},
    state_of,
};
use crate::{
    account::{NewCredential, issue, team_of},
    clock::{DAY, HOUR},
    data::Tx,
    door::{Call, error::Trouble},
};

const DEFAULT_DAYS: i64 = 90;
const LONGEST_GRACE: i64 = 168;

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Create {
    name: String,
    #[serde(default)]
    limits: KeyLimits,
    /// Left out means 90 days, `null` means it never expires.
    #[serde(default, deserialize_with = "present")]
    days: Option<Option<i64>>,
    /// Creates a key for one of the team's service accounts.
    #[serde(default)]
    for_service: Option<String>,
}

impl Create {
    /// Makes the key for this service account, whatever the body said.
    pub(in crate::account) fn for_service(mut self, account: &str) -> Self {
        self.for_service = Some(account.to_owned());
        self
    }
}

fn present<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Option<i64>>, D::Error> {
    Option::deserialize(from).map(Some)
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rotate {
    /// How many more hours the old token keeps working, 168 at most.
    #[serde(default)]
    grace_hours: i64,
}

/// Issues a new key row and returns its token.
fn cut(
    tx: &Tx,
    account: &str,
    name: &str,
    limits: &KeyLimits,
    expires_at: Option<i64>,
) -> Result<NewKey, Trouble> {
    let key = NewCredential {
        account,
        kind: "key",
        name,
        client: None,
        limits: &serde_json::to_string(limits)?,
        expires_at,
    };
    let issued = issue(tx.db, tx.now, &key)?;
    let sql = format!(
        "SELECT {COLUMNS} FROM credential c JOIN account a ON a.id = c.account WHERE c.id = ?1"
    );
    Ok(NewKey {
        key: tx.db.query_row(&sql, [&issued.id], stored)?.info,
        token: issued.token,
    })
}

pub async fn create(call: Call, who: Caller, asked: Create) -> Result<NewKey, Trouble> {
    let keeper = keeper(&call, &who)?;
    call.confirmed()?;
    let ip = call.ip.to_string();
    call.write(move |tx, access, who| {
        let name = name_of(&asked.name)?;
        let acts = asked.limits.acts.as_deref();
        if acts.is_some_and(|acts| !["read", "run", "write", "backup"].contains(&acts)) {
            return Err(Trouble::invalid_field(
                "limits.acts",
                "acts must be read, run, write or backup",
            ));
        }
        let account = match &asked.for_service {
            None => who.account.clone(),
            Some(service) => {
                let team: Option<String> = tx
                    .db
                    .query_row(
                        "SELECT team FROM account WHERE id = ?1 AND kind = 'service' AND state = 'active'",
                        [service],
                        |r| r.get(0),
                    )
                    .optional()?
                    .flatten();
                if keeper.is_key || !manages_team(access, who, team.as_deref())? {
                    return Err(Trouble::not_found());
                }
                service.clone()
            }
        };
        let team = team_of(tx.db, &account)?;
        let longest = team_rule(tx.db, team.as_deref())?;
        let days = match asked.days {
            Some(days) => days,
            None => Some(longest.map_or(DEFAULT_DAYS, |longest| longest.min(DEFAULT_DAYS))),
        };
        if days.is_some_and(|days| !(1..=LONGEST_DAYS).contains(&days)) {
            return Err(Trouble::invalid_field("days", format!("days must be between 1 and \
                {LONGEST_DAYS}")));
        }
        if let Some(longest) = longest
            && days.is_none_or(|days| days > longest)
        {
            return Err(Trouble::invalid_field(
                "days",
                match longest {
                    1 => "the team limits keys to 1 day at most".to_owned(),
                    _ => format!("the team limits keys to {longest} days at most"),
                },
            ));
        }
        let mut expires_at = days.map(|days| tx.now + days * DAY);
        // Without an expiry, a child key takes the parent's expiry when that is earlier.
        if asked.days.is_none()
            && keeper.is_key
            && let Some(parent) = keeper.expires_at
        {
            expires_at = expires_at.map(|until| until.min(parent));
        }
        within(&keeper, &asked.limits, expires_at)?;
        let made = cut(tx, &account, name, &asked.limits, expires_at)?;
        let takeover = asked.for_service.is_some()
            .then(|| opens_more(access, who, &account)).transpose()?;
        note(tx, who, &ip, "key.create", &made.key, team.as_deref(), takeover)?;
        Ok(made)
    })
    .await
}

pub async fn rotate(call: Call, who: Caller, asked: Rotate) -> Result<NewKey, Trouble> {
    let keeper = keeper(&call, &who)?;
    let confirmed = call.confirmed().is_ok();
    let (id, ip) = (call.spot.item.clone(), call.ip.to_string());
    if !(0..=LONGEST_GRACE).contains(&asked.grace_hours) {
        return Err(Trouble::invalid_field(
            "graceHours",
            "graceHours must be between 0 and 168",
        ));
    }
    call.write(move |tx, access, who| {
        let found = find(tx.db, access, who, &keeper, &id)?;
        // Ask after knowing the key really exists for this person, so a made-up ID does not answer
        // differently from a hidden one.
        if !confirmed {
            return Err(Trouble::confirm("password"));
        }
        let old = &found.info;
        // Rotating someone else's key would mean holding a token in their name.
        if old.account != who.account && !found.service {
            return Err(Trouble::forbidden(
                "only the key's owner can rotate its token",
            ));
        }
        if state_of(old, tx.now) != "active" {
            return Err(Trouble::conflict(
                "a revoked, disabled or expired key cannot be rotated",
            ));
        }
        let longest = team_rule(tx.db, found.team.as_deref())?;
        // The new key lives as long as the old key originally did, counted from now.
        let mut expires_at = old
            .expires_at
            .map(|until| tx.now + (until - old.created_at));
        if let Some(longest) = longest {
            let latest = tx.now + longest * DAY;
            expires_at = Some(expires_at.map_or(latest, |until| until.min(latest)));
        }
        if keeper.is_key
            && let Some(parent) = keeper.expires_at
        {
            expires_at = Some(expires_at.map_or(parent, |until| until.min(parent)));
        }
        within(&keeper, &old.limits, expires_at)?;
        let made = cut(tx, &old.account, &old.name, &old.limits, expires_at)?;
        let ends = tx.now + asked.grace_hours * HOUR;
        tx.db.execute(
            "UPDATE credential SET expires_at = min(ifnull(expires_at, ?2), ?2) WHERE id = ?1",
            params![id, ends],
        )?;
        let id = id.clone();
        tx.changed(|c| {
            c.credentials.insert(id);
        });
        let takeover = found
            .service
            .then(|| opens_more(access, who, &old.account))
            .transpose()?;
        note(
            tx,
            who,
            &ip,
            "key.rotate",
            &made.key,
            found.team.as_deref(),
            takeover,
        )?;
        Ok(made)
    })
    .await
}

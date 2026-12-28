//! Team rules for API keys: the longest lifetime of a new key.

use axum::http::Method;
use rusqlite::params;
use s1post_access::{Pass, need};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{keys::LONGEST_DAYS, me::Nothing};
use crate::{
    audit,
    door::{Call, Endpoint, Target, error::Trouble},
};

const PATH: &str = "/api/v1/team/key-policy";

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct KeyPolicy {
    /// `null` means no limit.
    pub max_days: Option<i64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    /// `null` means no limit. It has to be written out: if a missing field meant `null`, a mistaken
    /// call would drop the limit. Existing keys do not change.
    #[serde(deserialize_with = "Option::deserialize")]
    #[schemars(required)]
    max_days: Option<i64>,
}

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::key(
            Method::GET,
            PATH,
            Target::Team,
            "Longest lifetime of a new key",
            read,
        ),
        Endpoint::key(
            Method::PATCH,
            PATH,
            Target::Team,
            "Set the longest lifetime of a new key",
            change,
        ),
    ]
}

fn policy_of(db: &rusqlite::Connection, team: &str) -> Result<Value, Trouble> {
    let text: String = db.query_row("SELECT policy FROM team WHERE id = ?1", [team], |r| {
        r.get(0)
    })?;
    Ok(serde_json::from_str(&text)?)
}

async fn read(call: Call, _: Pass<need::TeamSettings>, _: Nothing) -> Result<KeyPolicy, Trouble> {
    let spot = call.spot.clone();
    call.read(move |db, access, who| {
        let pass = spot.pass::<need::TeamSettings>(access, who)?;
        let team = pass.path.team.as_deref().ok_or_else(Trouble::not_found)?;
        Ok(KeyPolicy {
            max_days: policy_of(db, team)?["keyMaxDays"].as_i64(),
        })
    })
    .await
}

async fn change(
    call: Call,
    _: Pass<need::TeamSettings>,
    asked: Change,
) -> Result<KeyPolicy, Trouble> {
    let max_days = asked.max_days;
    if max_days.is_some_and(|days| !(1..=LONGEST_DAYS).contains(&days)) {
        return Err(Trouble::invalid_field(
            "maxDays",
            format!("maxDays must be between 1 and {LONGEST_DAYS}, or null"),
        ));
    }
    let (spot, ip) = (call.spot.clone(), call.ip.to_string());
    call.write(move |tx, access, who| {
        let pass = spot.pass::<need::TeamSettings>(access, who)?;
        let team = pass.path.team.as_deref().ok_or_else(Trouble::not_found)?;
        // Only the key rules change; other rules stay as they are.
        let mut policy = policy_of(tx.db, team)?;
        match max_days {
            Some(days) => policy["keyMaxDays"] = days.into(),
            None => {
                if let Some(policy) = policy.as_object_mut() {
                    policy.remove("keyMaxDays");
                }
            }
        }
        tx.db.execute(
            "UPDATE team SET policy = ?2 WHERE id = ?1",
            params![team, policy.to_string()],
        )?;
        audit::write(
            tx.db,
            tx.now,
            &audit::Entry {
                team: Some(team),
                actor: Some(&who.account),
                credential: Some(&who.credential),
                ip: Some(&ip),
                act: "team.keyPolicy",
                place: &format!("team:{team}"),
                detail: json!({ "maxDays": max_days }),
                ..audit::Entry::default()
            },
        )?;
        Ok(KeyPolicy { max_days })
    })
    .await
}

//! Quy định của team về khóa API: hạn dài nhất cho khóa mới.

use axum::http::Method;
use rusqlite::params;
use s1post_access::{Pass, need};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::me::Nothing;
use crate::{
    audit,
    door::{Call, Endpoint, Target, error::Trouble},
};

const PATH: &str = "/api/v1/team/key-policy";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeyPolicy {
    /// Trống là không giới hạn. Khóa đã có không đổi.
    pub max_days: Option<i64>,
}

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::key(
            Method::GET,
            PATH,
            Target::Team,
            "Hạn dài nhất của khóa mới",
            read,
        ),
        Endpoint::key(
            Method::PATCH,
            PATH,
            Target::Team,
            "Đặt hạn dài nhất cho khóa mới",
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
    asked: KeyPolicy,
) -> Result<KeyPolicy, Trouble> {
    if asked.max_days.is_some_and(|days| days < 1) {
        return Err(Trouble::invalid_field(
            "maxDays",
            "maxDays là số ngày lớn hơn 0, hoặc null",
        ));
    }
    let (spot, ip) = (call.spot.clone(), call.ip.to_string());
    call.write(move |tx, access, who| {
        let pass = spot.pass::<need::TeamSettings>(access, who)?;
        let team = pass.path.team.as_deref().ok_or_else(Trouble::not_found)?;
        // Chỉ đổi khóa của mình, các quy định khác giữ nguyên.
        let mut policy = policy_of(tx.db, team)?;
        match asked.max_days {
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
                detail: json!({ "maxDays": asked.max_days }),
                ..audit::Entry::default()
            },
        )?;
        Ok(asked)
    })
    .await
}

//! Thu khóa.

use rusqlite::params;
use s1post_access::Caller;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    note,
    rules::{Stored, find, keeper, manages_team},
};
use crate::{
    account::{login::Done, me::Nothing, team_of},
    data::Tx,
    door::{Call, error::Trouble},
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Revoke {
    #[serde(default)]
    ids: Vec<String>,
    /// Thu mọi khóa của team, hoặc của riêng mình khi không quản lý khóa team.
    #[serde(default)]
    all: bool,
    /// Phải là `revoke` khi `all`.
    #[serde(default)]
    confirm: String,
}

#[derive(Serialize, JsonSchema)]
pub struct RevokedKeys {
    revoked: usize,
}

fn revoke(tx: &Tx, who: &Caller, ip: &str, found: &Stored) -> Result<bool, Trouble> {
    let done = tx.db.execute(
        "UPDATE credential SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL",
        params![found.info.id, tx.now],
    )?;
    if done == 0 {
        return Ok(false);
    }
    let id = found.info.id.clone();
    tx.changed(|c| {
        c.credentials.insert(id);
    });
    note(
        tx,
        who,
        ip,
        "key.revoke",
        &found.info,
        found.team.as_deref(),
    )?;
    Ok(true)
}

pub async fn revoke_one(call: Call, who: Caller, _: Nothing) -> Result<Done, Trouble> {
    let keeper = keeper(&call, &who)?;
    let (id, ip) = (call.spot.item.clone(), call.ip.to_string());
    let confirmed = call.confirmed().is_ok();
    call.write(move |tx, access, who| {
        let found = find(tx.db, access, who, &keeper, &id)?;
        if found.info.account != who.account && !confirmed {
            return Err(Trouble::confirm("password"));
        }
        revoke(tx, who, &ip, &found)?;
        Ok(Done {})
    })
    .await
}

pub async fn revoke_many(call: Call, who: Caller, asked: Revoke) -> Result<RevokedKeys, Trouble> {
    let keeper = keeper(&call, &who)?;
    if asked.all && asked.confirm != "revoke" {
        return Err(Trouble::invalid_field(
            "confirm",
            "thu tất cả thì gửi kèm confirm là revoke",
        ));
    }
    if asked.ids.len() > 500 {
        return Err(Trouble::too_large("thu tối đa 500 khóa một lần"));
    }
    let ip = call.ip.to_string();
    let confirmed = call.confirmed().is_ok();
    call.write(move |tx, access, who| {
        let ids = match asked.all {
            false => asked.ids.clone(),
            true => {
                let team = team_of(tx.db, &who.account)?;
                let whole = !keeper.is_key && manages_team(access, who, team.as_deref())?;
                tx.db
                    .prepare(
                        "SELECT id FROM credential WHERE kind = 'key' AND revoked_at IS NULL
                           AND CASE WHEN ?1 THEN team = ?2 ELSE account = ?3 END",
                    )?
                    .query_map(params![whole, team, who.account], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?
            }
        };
        let mut revoked = 0;
        let mut own_key = None;
        for id in ids {
            // Một ID không thấy được thì cả lượt hỏng, không thu nửa chừng.
            let found = find(tx.db, access, who, &keeper, &id)?;
            if found.info.account != who.account && !confirmed {
                return Err(Trouble::confirm("password"));
            }
            // Khóa đang gọi thu sau cùng, kẻo giữa chừng nó hết quyền thu những khóa còn lại.
            if found.info.id == who.credential {
                own_key = Some(found);
                continue;
            }
            revoked += usize::from(revoke(tx, who, &ip, &found)?);
        }
        if let Some(found) = own_key {
            revoked += usize::from(revoke(tx, who, &ip, &found)?);
        }
        Ok(RevokedKeys { revoked })
    })
    .await
}

//! Khóa API. Quyền thật của một khóa luôn là phần chung của quyền người tạo lúc gọi và giới hạn của
//! khóa, nên người tạo mất quyền thì khóa cũng mất.

use axum::http::Method;
use rusqlite::{OptionalExtension, params};
use s1post_access::Caller;
use s1post_wire::{KeyInfo, KeyLimits, NewKey};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::json;

mod rules;

use rules::{COLUMNS, Stored, find, keeper, manages_team, name_of, stored, team_rule, within};

use super::{NewCredential, issue, login::Done, me::Nothing};
use crate::{
    audit,
    clock::DAY,
    data::Tx,
    door::{Call, Endpoint, error::Trouble},
};

const DEFAULT_DAYS: i64 = 90;
pub(super) const LONGEST_DAYS: i64 = 100 * 365;
const LONGEST_GRACE: i64 = 168;
const HOUR: i64 = 60 * 60 * 1000;

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Create {
    name: String,
    #[serde(default)]
    limits: KeyLimits,
    /// Bỏ trống là 90 ngày, `null` là không hết hạn.
    #[serde(default, deserialize_with = "present")]
    days: Option<Option<i64>>,
    /// Tạo khóa cho một tài khoản dịch vụ của team.
    #[serde(default)]
    for_service: Option<String>,
}

fn present<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Option<i64>>, D::Error> {
    Option::deserialize(from).map(Some)
}

#[derive(Deserialize, JsonSchema)]
pub struct Filter {
    /// `mine` (mặc định) hoặc `team`.
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    q: Option<String>,
    /// `active`, `off`, `expired` hoặc `revoked`.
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

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rotate {
    /// Token cũ còn dùng được thêm chừng này giờ, tối đa 168.
    #[serde(default)]
    grace_hours: i64,
}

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

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::session(Method::POST, "/api/v1/keys", "Tạo khóa API", create),
        Endpoint::session(Method::GET, "/api/v1/keys", "Liệt kê khóa API", list),
        Endpoint::session(
            Method::POST,
            "/api/v1/keys/revoke",
            "Thu nhiều khóa",
            revoke_many,
        ),
        Endpoint::session(Method::GET, "/api/v1/keys/{id}", "Xem một khóa", read_one),
        Endpoint::session(
            Method::PATCH,
            "/api/v1/keys/{id}",
            "Đổi tên, tắt bật khóa",
            patch,
        ),
        Endpoint::session(
            Method::POST,
            "/api/v1/keys/{id}/rotate",
            "Đổi token của khóa",
            rotate,
        ),
        Endpoint::session(
            Method::DELETE,
            "/api/v1/keys/{id}",
            "Thu một khóa",
            revoke_one,
        ),
    ]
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
) -> Result<(), Trouble> {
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
            detail: json!({ "name": key.name, "account": key.account_name, "limits": key.limits }),
            ..audit::Entry::default()
        },
    )
}

/// Cấp một dòng khóa mới và trả token của nó.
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

async fn create(call: Call, who: Caller, asked: Create) -> Result<NewKey, Trouble> {
    let keeper = keeper(&call, &who)?;
    call.confirmed()?;
    let ip = call.ip.to_string();
    call.write(move |tx, access, who| {
        let name = name_of(&asked.name)?;
        let acts = asked.limits.acts.as_deref();
        if acts.is_some_and(|acts| !["read", "run", "write", "backup"].contains(&acts)) {
            return Err(Trouble::invalid_field(
                "limits.acts",
                "acts là read, run, write hoặc backup",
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
        let team = super::team_of(tx.db, &account)?;
        let longest = team_rule(tx.db, team.as_deref())?;
        let days = match asked.days {
            Some(days) => days,
            None => Some(longest.map_or(DEFAULT_DAYS, |longest| longest.min(DEFAULT_DAYS))),
        };
        if days.is_some_and(|days| !(1..=LONGEST_DAYS).contains(&days)) {
            return Err(Trouble::invalid_field("days", format!("days là số ngày từ 1 tới {LONGEST_DAYS}")));
        }
        if let Some(longest) = longest
            && days.is_none_or(|days| days > longest)
        {
            return Err(Trouble::invalid_field(
                "days",
                format!("team chỉ cho khóa sống tối đa {longest} ngày"),
            ));
        }
        let mut expires_at = days.map(|days| tx.now + days * DAY);
        // Không nói hạn thì khóa con lấy hạn của khóa cha nếu hạn đó sớm hơn.
        if asked.days.is_none()
            && keeper.is_key
            && let Some(parent) = keeper.expires_at
        {
            expires_at = expires_at.map(|until| until.min(parent));
        }
        within(&keeper, &asked.limits, expires_at)?;
        let made = cut(tx, &account, name, &asked.limits, expires_at)?;
        note(tx, who, &ip, "key.create", &made.key, team.as_deref())?;
        Ok(made)
    })
    .await
}

async fn list(call: Call, who: Caller, asked: Filter) -> Result<Vec<KeyInfo>, Trouble> {
    let keeper = keeper(&call, &who)?;
    call.read(move |db, access, who| {
        let team = super::team_of(db, &who.account)?;
        let whole = match asked.scope.as_deref() {
            None | Some("mine") => false,
            Some("team") => {
                if keeper.is_key || !manages_team(access, who, team.as_deref())? {
                    return Err(Trouble::forbidden("bạn không quản lý khóa của team"));
                }
                true
            }
            Some(_) => return Err(Trouble::invalid_field("scope", "scope là mine hoặc team")),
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
                "state là active, off, expired hoặc revoked",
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
        // Đụng khóa của người khác là việc nặng.
        if found.info.account != who.account && !confirmed {
            return Err(Trouble::confirm("password"));
        }
        if asked.off == Some(false) {
            if ["expired", "revoked"].contains(&state_of(&found.info, tx.now)) {
                return Err(Trouble::conflict(
                    "khóa đã thu hay hết hạn thì không bật lại được, tạo khóa mới",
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
        note(tx, who, &ip, "key.change", &key, found.team.as_deref())?;
        Ok(key)
    })
    .await
}

async fn rotate(call: Call, who: Caller, asked: Rotate) -> Result<NewKey, Trouble> {
    let keeper = keeper(&call, &who)?;
    let confirmed = call.confirmed().is_ok();
    let (id, ip) = (call.spot.item.clone(), call.ip.to_string());
    if !(0..=LONGEST_GRACE).contains(&asked.grace_hours) {
        return Err(Trouble::invalid_field(
            "graceHours",
            "graceHours từ 0 tới 168",
        ));
    }
    call.write(move |tx, access, who| {
        let found = find(tx.db, access, who, &keeper, &id)?;
        // Hỏi sau khi biết khóa có thật với người này, kẻo ID bịa trả lời khác ID không được thấy.
        if !confirmed {
            return Err(Trouble::confirm("password"));
        }
        let old = &found.info;
        // Xoay khóa của người khác là cầm được token mang tên họ.
        if old.account != who.account && !found.service {
            return Err(Trouble::forbidden("chỉ chủ khóa mới đổi được token của nó"));
        }
        if state_of(old, tx.now) != "active" {
            return Err(Trouble::conflict(
                "khóa đã thu, tắt hay hết hạn thì không xoay được",
            ));
        }
        let longest = team_rule(tx.db, found.team.as_deref())?;
        // Khóa mới sống đúng bằng hạn ban đầu của khóa cũ, tính lại từ bây giờ.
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
        note(tx, who, &ip, "key.rotate", &made.key, found.team.as_deref())?;
        Ok(made)
    })
    .await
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

async fn revoke_one(call: Call, who: Caller, _: Nothing) -> Result<Done, Trouble> {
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

async fn revoke_many(call: Call, who: Caller, asked: Revoke) -> Result<RevokedKeys, Trouble> {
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
                let team = super::team_of(tx.db, &who.account)?;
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

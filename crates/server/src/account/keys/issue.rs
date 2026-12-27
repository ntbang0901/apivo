//! Tạo khóa mới và đổi token của khóa đang có.

use rusqlite::{OptionalExtension, params};
use s1post_access::Caller;
use s1post_wire::{KeyLimits, NewKey};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer};

use super::{
    LONGEST_DAYS, note,
    rules::{COLUMNS, find, keeper, manages_team, name_of, stored, team_rule, within},
    state_of,
};
use crate::{
    account::{NewCredential, issue, team_of},
    clock::DAY,
    data::Tx,
    door::{Call, error::Trouble},
};

const DEFAULT_DAYS: i64 = 90;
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
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rotate {
    /// Token cũ còn dùng được thêm chừng này giờ, tối đa 168.
    #[serde(default)]
    grace_hours: i64,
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
        let team = team_of(tx.db, &account)?;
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

pub async fn rotate(call: Call, who: Caller, asked: Rotate) -> Result<NewKey, Trouble> {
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

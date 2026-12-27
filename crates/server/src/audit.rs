//! Nhật ký chỉ thêm, ghi trong cùng giao dịch với việc được ghi. Không bao giờ có token hay giá trị
//! trong `detail`.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
};

use axum::{
    extract::Request,
    http::{Method, header},
    response::{IntoResponse, Response},
};
use rusqlite::{Connection, params};
use s1post_access::{On, Pass, need};
use s1post_wire::AuditLine;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use crate::{
    clock::utc,
    data::Writer,
    door::{Call, Endpoint, Target, error::Trouble, json as json_of, params as params_of},
};

const MINUTE: i64 = 60_000;

/// Một việc đáng ghi.
pub struct Entry<'a> {
    pub team: Option<&'a str>,
    pub actor: Option<&'a str>,
    pub credential: Option<&'a str>,
    pub ip: Option<&'a str>,
    pub act: &'a str,
    /// Dạng `loại:mã`, ví dụ `workspace:w-1`.
    pub place: &'a str,
    pub allowed: bool,
    pub times: i64,
    pub detail: Value,
}

impl Default for Entry<'_> {
    fn default() -> Self {
        Self {
            team: None,
            actor: None,
            credential: None,
            ip: None,
            act: "",
            place: "",
            allowed: true,
            times: 1,
            detail: Value::Null,
        }
    }
}

pub fn write(db: &Connection, at: i64, entry: &Entry) -> Result<(), Trouble> {
    db.prepare_cached(
        "INSERT INTO audit (at, team, actor, credential, ip, act, place, allowed, times, detail)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
    )?
    .execute(params![
        at,
        entry.team,
        entry.actor,
        entry.credential,
        entry.ip,
        entry.act,
        entry.place,
        entry.allowed,
        entry.times,
        entry.detail.to_string(),
    ])?;
    Ok(())
}

const FLUSHED: usize = 10_000;
const PAGE: i64 = 200;
const LARGEST_PAGE: i64 = 10_000;

/// Một lượt bị từ chối, trước khi gom.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Refusal {
    pub actor: Option<String>,
    pub credential: Option<String>,
    pub team: Option<String>,
    pub ip: Option<String>,
    pub act: String,
    pub place: String,
}

/// Lượt bị từ chối gom theo người, việc và phút trong bộ nhớ, mỗi nhóm ghi một dòng có `times`: người
/// dò quyền không làm đầy ổ được.
#[derive(Default)]
pub struct Denials(Mutex<HashMap<Group, (Refusal, i64)>>);

/// Người, việc và phút.
type Group = (Option<String>, String, i64);

impl Denials {
    pub fn note(&self, now: i64, refusal: &Refusal) {
        let key = (refusal.actor.clone(), refusal.act.clone(), now / MINUTE);
        let mut pending = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if pending.len() >= FLUSHED && !pending.contains_key(&key) {
            return;
        }
        pending.entry(key).or_insert_with(|| (refusal.clone(), 0)).1 += 1;
    }

    /// Ghi những phút đã qua hẳn trước `now`.
    pub async fn flush(&self, writer: &Writer, now: i64) -> Result<(), Trouble> {
        let due: Vec<(i64, Refusal, i64)> = {
            let mut pending = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            let keys: Vec<_> = pending
                .keys()
                .filter(|key| key.2 < now / MINUTE)
                .cloned()
                .collect();
            keys.into_iter()
                .filter_map(|key| {
                    let (refusal, times) = pending.remove(&key)?;
                    Some((key.2 * MINUTE, refusal, times))
                })
                .collect()
        };
        if due.is_empty() {
            return Ok(());
        }
        writer
            .run(move |tx| {
                for (at, refusal, times) in &due {
                    let entry = Entry {
                        team: refusal.team.as_deref(),
                        actor: refusal.actor.as_deref(),
                        credential: refusal.credential.as_deref(),
                        ip: refusal.ip.as_deref(),
                        act: &refusal.act,
                        place: &refusal.place,
                        allowed: false,
                        times: *times,
                        detail: Value::Null,
                    };
                    write(tx.db, *at, &entry)?;
                }
                Ok(())
            })
            .await
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct Filter {
    #[serde(default)]
    pub team: Option<String>,
    #[serde(default)]
    pub actor: Option<String>,
    #[serde(default)]
    pub act: Option<String>,
    /// Mili giây từ 1970.
    #[serde(default)]
    pub from: Option<i64>,
    #[serde(default)]
    pub to: Option<i64>,
    /// Chỉ lấy dòng cũ hơn số thứ tự này.
    #[serde(default)]
    pub before: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
    /// `json` (mặc định) hoặc `csv`.
    #[serde(default)]
    pub format: Option<String>,
}

/// Mới nhất trước. `server_wide` thì kèm cả những dòng không thuộc team nào.
pub fn lines(
    db: &Connection,
    team: &str,
    server_wide: bool,
    filter: &Filter,
) -> Result<Vec<AuditLine>, Trouble> {
    let limit = filter.limit.unwrap_or(PAGE).clamp(1, LARGEST_PAGE);
    let mut query = db.prepare(
        "SELECT l.seq, l.at, l.team, l.actor, a.name, l.credential, l.ip, l.act, l.place, l.allowed,
                l.times, l.detail
         FROM audit l LEFT JOIN account a ON a.id = l.actor
         WHERE (l.team = ?1 OR (?2 AND l.team IS NULL))
           AND (?3 IS NULL OR l.actor = ?3) AND (?4 IS NULL OR l.act = ?4)
           AND (?5 IS NULL OR l.at >= ?5) AND (?6 IS NULL OR l.at < ?6)
           AND (?7 IS NULL OR l.seq < ?7)
         ORDER BY l.seq DESC LIMIT ?8",
    )?;
    let rows = query.query_map(
        params![
            team,
            server_wide,
            filter.actor,
            filter.act,
            filter.from,
            filter.to,
            filter.before,
            limit
        ],
        |r| {
            let detail: String = r.get(11)?;
            Ok(AuditLine {
                seq: r.get(0)?,
                at: r.get(1)?,
                team: r.get(2)?,
                actor: r.get(3)?,
                actor_name: r.get(4)?,
                credential: r.get(5)?,
                ip: r.get(6)?,
                act: r.get(7)?,
                place: r.get(8)?,
                allowed: r.get(9)?,
                times: r.get(10)?,
                detail: serde_json::from_str(&detail).unwrap_or(Value::Null),
            })
        },
    )?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn csv(lines: &[AuditLine]) -> String {
    let mut out = String::from(
        "seq,at,team,actor,actorName,credential,ip,act,place,allowed,times,detail\r\n",
    );
    for line in lines {
        let text = |value: &Option<String>| value.clone().unwrap_or_default();
        let detail = match &line.detail {
            Value::Null => String::new(),
            detail => detail.to_string(),
        };
        let cells = [
            line.seq.to_string(),
            utc(line.at),
            text(&line.team),
            text(&line.actor),
            text(&line.actor_name),
            text(&line.credential),
            text(&line.ip),
            line.act.clone(),
            line.place.clone(),
            line.allowed.to_string(),
            line.times.to_string(),
            detail,
        ];
        let row: Vec<String> = cells.iter().map(|cell| quoted(cell)).collect();
        out += &row.join(",");
        out += "\r\n";
    }
    out
}

/// Tên người dùng đặt nằm trong nhật ký, nên ô mở đầu bằng dấu của công thức được thêm dấu nháy để
/// bảng tính không chạy nó.
fn quoted(cell: &str) -> String {
    let formula = cell.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let safe = if formula {
        format!("'{cell}")
    } else {
        cell.to_owned()
    };
    format!("\"{}\"", safe.replace('"', "\"\""))
}

pub fn endpoints() -> Vec<Endpoint> {
    vec![Endpoint::raw::<need::Audit, _, _>(
        Method::GET,
        "/api/v1/audit",
        Target::Team,
        "Nhật ký của team, dạng JSON hoặc CSV",
        read,
    )]
}

async fn read(call: Call, _: Pass<need::Audit>, request: Request) -> Result<Response, Trouble> {
    let mut filter: Filter = params_of(&call, request).await?;
    let format = filter.format.clone();
    // Xuất file là để lấy hết, không phải xem một trang.
    if format.as_deref() == Some("csv") {
        filter.limit.get_or_insert(LARGEST_PAGE);
    }
    let spot = call.spot.clone();
    let lines = call
        .read(move |db, access, who| {
            let pass = spot.pass::<need::Audit>(access, who)?;
            let team = pass.path.team.as_deref().ok_or_else(Trouble::not_found)?;
            let server_wide = access.check::<need::Audit>(who, On::Server).is_ok();
            lines(db, team, server_wide, &filter)
        })
        .await?;
    match format.as_deref() {
        None | Some("json") => Ok(json_of(&lines)),
        Some("csv") => Ok((
            [
                (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
                (
                    header::CONTENT_DISPOSITION,
                    "attachment; filename=\"audit.csv\"",
                ),
            ],
            csv(&lines),
        )
            .into_response()),
        Some(_) => Err(Trouble::invalid_field("format", "format là json hoặc csv")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_cannot_become_a_spreadsheet_formula() {
        assert_eq!(quoted("=1+1"), "\"'=1+1\"");
        assert_eq!(quoted("a \"b\", c"), "\"a \"\"b\"\", c\"");
    }
}

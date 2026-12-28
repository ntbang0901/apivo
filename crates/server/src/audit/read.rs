//! Viewing and exporting the audit log.

use axum::{
    body::Body,
    extract::Request,
    http::{Method, header},
    response::{IntoResponse, Response},
};
use futures_util::{StreamExt, stream};
use rusqlite::{Connection, params};
use s1post_access::{On, Pass, need};
use s1post_wire::AuditLine;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use crate::{
    clock::utc,
    door::{Call, Endpoint, Target, error::Trouble, json as json_of, params as params_of},
};

const PAGE: i64 = 200;
const LARGEST_PAGE: i64 = 10_000;
const EXPORT_PAGE: i64 = 2000;
const COLUMNS: &str = "seq,at,team,actor,actorName,credential,ip,act,place,allowed,times,detail";

#[derive(Clone, Deserialize, JsonSchema)]
struct Filter {
    #[serde(default)]
    actor: Option<String>,
    #[serde(default)]
    act: Option<String>,
    /// Milliseconds since 1970.
    #[serde(default)]
    from: Option<i64>,
    #[serde(default)]
    to: Option<i64>,
    /// Only rows older than this sequence number.
    #[serde(default)]
    before: Option<i64>,
    #[serde(default)]
    limit: Option<i64>,
    /// `json` (default) or `csv`.
    #[serde(default)]
    format: Option<String>,
}

/// Newest first. `server_wide` also includes rows that belong to no team.
fn lines(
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

fn csv(lines: &[AuditLine]) -> String {
    let mut out = String::new();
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

/// Names typed by users end up in the log, so a cell starting with a formula character gets a quote
/// added, to keep spreadsheets from running it.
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
    vec![
        Endpoint::raw::<need::Audit, _, _>(
            Method::GET,
            "/api/v1/audit",
            Target::Team,
            "Team audit log, as JSON or CSV",
            read,
        )
        .reading_query::<Filter>(),
    ]
}

async fn page(call: &Call, filter: Filter) -> Result<Vec<AuditLine>, Trouble> {
    let spot = call.spot.clone();
    call.read(move |db, access, who| {
        let pass = spot.pass::<need::Audit>(access, who)?;
        let team = pass.path.team.as_deref().ok_or_else(Trouble::not_found)?;
        let server_wide = access.check::<need::Audit>(who, On::Server).is_ok();
        lines(db, team, server_wide, &filter)
    })
    .await
}

async fn read(call: Call, _: Pass<need::Audit>, request: Request) -> Result<Response, Trouble> {
    let filter: Filter = params_of(&call, request).await?;
    match filter.format.as_deref() {
        None | Some("json") => Ok(json_of(&page(&call, filter).await?)),
        Some("csv") => export(call, filter).await,
        Some(_) => Err(Trouble::invalid_field(
            "format",
            "format must be json or csv",
        )),
    }
}

/// Without `limit`, everything is returned. Sent page by page, because the whole log can be larger
/// than the server's memory; on a failure midway the connection is cut, so the downloader knows the
/// file is incomplete.
async fn export(call: Call, mut filter: Filter) -> Result<Response, Trouble> {
    let everything = filter.limit.is_none();
    filter.limit.get_or_insert(EXPORT_PAGE);
    let first = page(&call, filter.clone()).await?;
    let start = first.last().map(|line| line.seq).filter(|_| everything);
    let head = format!("{COLUMNS}\r\n{}", csv(&first));
    let rest = stream::try_unfold((call, start), move |(call, before)| {
        let filter = Filter {
            before,
            ..filter.clone()
        };
        async move {
            if before.is_none() {
                return Ok(None);
            }
            let next = page(&call, filter)
                .await
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            let last = next.last().map(|line| line.seq);
            Ok::<_, std::io::Error>(last.map(|last| (csv(&next), (call, Some(last)))))
        }
    });
    let body = Body::from_stream(stream::iter([Ok(head)]).chain(rest));
    let headers = [
        (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
        (
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"audit.csv\"",
        ),
    ];
    Ok((headers, body).into_response())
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

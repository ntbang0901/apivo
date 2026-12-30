//! `logs` and `audit`, for when nobody can sign in.

use std::{path::Path, time::Duration};

use rusqlite::{Connection, OpenFlags, params};
use serde_json::{Value, json};

use super::{is_set_up, say};
use crate::{
    clock::{Clock, DAY, HOUR, utc},
    data::open::SERVER_DB,
    door::error::Trouble,
    log,
};

/// `30m`, `1h` or `7d` before now.
fn ago(text: &str) -> Result<i64, Trouble> {
    let wrong = || Trouble::invalid(format!("write a time like 30m, 1h or 7d, not {text}"));
    let (number, unit) = text
        .split_at_checked(text.len().saturating_sub(1))
        .ok_or_else(wrong)?;
    let unit = match unit {
        "m" => 60_000,
        "h" => HOUR,
        "d" => DAY,
        _ => return Err(wrong()),
    };
    let number: i64 = number.parse().map_err(|_| wrong())?;
    let millis = number.checked_mul(unit).ok_or_else(wrong)?;
    Ok(Clock::default().now().saturating_sub(millis))
}

/// The kept lines that are wanted.
fn wanted(lines: Vec<String>, since: Option<&str>, request: Option<&str>) -> Vec<String> {
    lines
        .into_iter()
        .filter(|line| {
            let found: Value = serde_json::from_str(line).unwrap_or_default();
            // UTC times of one shape compare as text.
            since.is_none_or(|since| found["at"].as_str().is_none_or(|at| at >= since))
                && request.is_none_or(|id| found["requestId"] == id)
        })
        .collect()
}

pub async fn logs(
    data: &Path,
    follow: bool,
    since: Option<String>,
    request: Option<String>,
) -> Result<String, Trouble> {
    let since = since.as_deref().map(ago).transpose()?.map(utc);
    let lines = log::read(data);
    let mut last = lines.last().cloned();
    let shown = wanted(lines, since.as_deref(), request.as_deref());
    if !follow {
        if shown.is_empty() {
            return Ok("no matching log line is kept".into());
        }
        return Ok(shown.join("\n"));
    }
    shown.iter().for_each(|line| say(line));
    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => return Ok(String::new()),
            () = tokio::time::sleep(Duration::from_secs(1)) => {}
        }
        let lines = log::read(data);
        let new = match last
            .as_ref()
            .and_then(|last| lines.iter().rposition(|line| line == last))
        {
            Some(at) => lines.get(at + 1..).unwrap_or_default().to_vec(),
            None => lines.clone(),
        };
        last = lines.last().cloned().or(last);
        wanted(new, None, request.as_deref())
            .iter()
            .for_each(|line| say(line));
    }
}

pub fn audit(data: &Path, since: Option<String>, json: bool) -> Result<String, Trouble> {
    if !is_set_up(data)? {
        return Err(Trouble::conflict(
            "there is no server in the data folder yet",
        ));
    }
    let since = since.as_deref().map(ago).transpose()?.unwrap_or(0);
    let db = Connection::open_with_flags(data.join(SERVER_DB), OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "query_only", true)?;
    let mut query = db.prepare(
        "SELECT l.at, a.login, a.name, l.ip, l.act, l.place, l.allowed, l.times
         FROM audit l LEFT JOIN account a ON a.id = l.actor WHERE l.at >= ?1 ORDER BY l.seq",
    )?;
    let lines = query
        .query_map(params![since], |r| {
            let login: Option<String> = r.get(1)?;
            let name: Option<String> = r.get(2)?;
            Ok(json!({
                "at": utc(r.get(0)?),
                "who": login.or(name),
                "ip": r.get::<_, Option<String>>(3)?,
                "act": r.get::<_, String>(4)?,
                "place": r.get::<_, String>(5)?,
                "allowed": r.get::<_, bool>(6)?,
                "times": r.get::<_, i64>(7)?,
            }))
        })?
        .collect::<rusqlite::Result<Vec<Value>>>()?;
    if json {
        return Ok(serde_json::to_string(&lines)?);
    }
    let text: Vec<String> = lines
        .iter()
        .map(|line| {
            let field = |name: &str| line[name].as_str().unwrap_or("-").to_owned();
            let refused = if line["allowed"] == true {
                ""
            } else {
                " refused"
            };
            let times = match line["times"].as_i64() {
                Some(times) if times > 1 => format!(" x{times}"),
                _ => String::new(),
            };
            format!(
                "{} {} {} {} {}{refused}{times}",
                field("at"),
                field("who"),
                field("ip"),
                field("act"),
                field("place")
            )
        })
        .collect();
    Ok(text.join("\n"))
}

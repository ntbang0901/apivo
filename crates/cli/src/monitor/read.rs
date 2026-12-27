//! Xem các lượt đã chạy và số liệu.

use anyhow::{Result, bail};
use s1post_local::now;
use serde_json::{Value, json};
use time::{Date, Month};

use super::{
    args::{MetricsArgs, RunsArgs, RunsCommand},
    one,
    session::{Session, id_of, name_of},
    show::{self, Time, line, said, table},
};
use crate::output::print;

const HOUR: i64 = 60 * 60 * 1000;

const DAY: i64 = 24 * HOUR;

const FAILURES: [&str; 4] = ["failed", "error", "timedOut", "blocked"];

fn day(typed: &str) -> Option<Date> {
    let mut parts = typed.splitn(3, '-');
    let mut number = || parts.next()?.parse::<i32>().ok();
    let (year, month, day) = (number()?, number()?, number()?);
    let month = Month::try_from(u8::try_from(month).ok()?).ok()?;
    Date::from_calendar_date(year, month, u8::try_from(day).ok()?).ok()
}

/// `30m`, `24h`, `7d` là trước bây giờ chừng đó; `2026-05-31` là đầu ngày đó theo giờ máy.
fn moment(typed: &str, time: Time) -> Result<i64> {
    let back = |unit: char, size: i64| {
        let number = typed.strip_suffix(unit)?.parse::<u32>().ok()?;
        Some(now() - i64::from(number) * size)
    };
    let ago = back('m', 60 * 1000)
        .or_else(|| back('h', HOUR))
        .or_else(|| back('d', DAY));
    if let Some(at) = ago {
        return Ok(at);
    }
    let Some(date) = day(typed) else {
        bail!("không hiểu mốc \"{typed}\", ví dụ 30m, 24h, 7d hoặc 2026-05-31");
    };
    let start = date.midnight().assume_offset(time.0);
    Ok(start.unix_timestamp() * 1000)
}

pub fn caller(trigger: &Value) -> &'static str {
    match trigger.as_str().unwrap_or_default() {
        "schedule" => "lịch",
        "manual" => "bấm chạy",
        "cli" => "dòng lệnh",
        _ => "-",
    }
}

fn of(bad: &Value, all: &Value) -> String {
    match all.as_u64().unwrap_or_default() {
        0 => "-".into(),
        all => format!("{}/{all}", all - bad.as_u64().unwrap_or_default().min(all)),
    }
}

pub async fn runs(session: &Session, args: &RunsArgs, time: Time) -> Result<u8> {
    if let Some(RunsCommand::Get {
        number,
        failed_only,
        json,
    }) = args.command
    {
        return one::one_run(session, number, failed_only, json, time).await;
    }
    let typed = args.monitor.as_deref().unwrap_or_default();
    let monitor = session.monitor(typed, true).await?;
    // Lấy dư một lượt để biết còn lượt cũ hơn hay không.
    let asked = args.limit.saturating_add(1);
    let mut params = json!({ "id": id_of(&monitor), "limit": asked });
    if let Some(cursor) = args.cursor {
        params["before"] = json!(cursor);
    }
    if args.failed_only {
        params["outcomes"] = json!(FAILURES);
    } else if !args.result.is_empty() {
        params["outcomes"] = json!(args.result);
    }
    if let Some(trigger) = &args.trigger {
        params["triggers"] = json!([trigger]);
    }
    if let Some(since) = &args.since {
        params["from"] = json!(moment(since, time)?);
    }
    let found = session.call("monitor.points", params).await?;
    let mut points = found.as_array().cloned().unwrap_or_default();
    let has_more = points.len() > args.limit as usize;
    points.truncate(args.limit as usize);
    let older = points
        .last()
        .filter(|_| has_more)
        .map(|point| format!("Còn lượt cũ hơn, xem tiếp: thêm --cursor {}", point["id"]));
    if args.json {
        show::json(&Value::Array(points))?;
        older.iter().for_each(|text| said(text));
        return Ok(0);
    }
    if points.is_empty() {
        said("Chưa có lượt nào khớp.");
        return Ok(0);
    }
    let head = [
        "SỐ",
        "LÚC",
        "GỌI BỞI",
        "KẾT QUẢ",
        "REQUEST ĐẠT",
        "TEST ĐẠT",
        "CHỜ TB",
        "GHI CHÚ",
    ];
    let mut rows = vec![head.map(str::to_owned).to_vec()];
    rows.extend(points.iter().map(|point| {
        vec![
            point["id"].to_string(),
            time.of(&point["at"]),
            caller(&point["trigger"]).to_owned(),
            show::outcome(&point["outcome"]).to_owned(),
            of(&point["bad"], &point["requests"]),
            of(&point["testsFailed"], &point["tests"]),
            show::millis(&point["average"]),
            show::text(&point["note"]),
        ]
    }));
    print(table(&rows).as_bytes())?;
    older.iter().for_each(|text| said(text));
    Ok(0)
}

pub async fn metrics(session: &Session, args: &MetricsArgs, time: Time) -> Result<u8> {
    let monitor = session.monitor(&args.one.monitor, true).await?;
    let to = match &args.until {
        Some(until) => moment(until, time)?,
        None => now() + 1,
    };
    let from = match &args.since {
        Some(since) => moment(since, time)?,
        None => to - 7 * DAY,
    };
    let bins = ((to - from) / DAY).clamp(1, 120);
    let params = json!({ "id": id_of(&monitor), "from": from, "to": to, "bins": bins });
    let mut found = session.call("monitor.metrics", params).await?;
    if let Some(requests) = found["requests"].as_array_mut() {
        requests.truncate(args.limit as usize);
    }
    if args.one.json {
        show::json(&found)?;
        return Ok(0);
    }
    let total = &found["total"];
    line(&format!(
        "{}, từ {} tới {}",
        name_of(&monitor),
        time.at(from),
        time.at(to)
    ))?;
    line(&format!(
        "{} lượt đã gửi, {} lượt hỏng, {} lần lỡ lịch. Chờ server trung bình {}, 95% dưới {}",
        total["runs"],
        total["failed"],
        total["missed"],
        show::millis(&total["average"]),
        show::millis(&total["p95"])
    ))?;
    let requests = found["requests"].as_array().cloned().unwrap_or_default();
    if requests.is_empty() {
        return Ok(0);
    }
    let head = ["REQUEST", "SỐ LƯỢT", "HỎNG", "TRUNG VỊ", "95% DƯỚI"];
    let mut rows = vec![head.map(str::to_owned).to_vec()];
    rows.extend(requests.iter().map(|one| {
        let name = match show::text(&one["name"]) {
            name if name.is_empty() => "(không còn nữa)".into(),
            name => name,
        };
        vec![
            name,
            one["runs"].to_string(),
            one["failed"].to_string(),
            show::millis(&one["median"]),
            show::millis(&one["p95"]),
        ]
    }));
    print(table(&rows).as_bytes())?;
    Ok(0)
}

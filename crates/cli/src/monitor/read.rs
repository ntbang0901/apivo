//! Xem monitor, các lượt đã chạy và số liệu.

use std::io::{self, Write as _};

use anyhow::{Result, bail};
use s1post_local::now;
use s1post_store::Workspace;
use serde_json::{Value, json};
use time::{Date, Month};

use super::{
    args::{Health, ListArgs, MetricsArgs, OneArgs, RunsArgs, RunsCommand, Sort, State},
    session::{self, Session, id_of, name_of},
    show::{self, Time, line, table},
};
use crate::{output::print, text::clean};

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

fn said(text: &str) {
    let _ = writeln!(io::stderr(), "{text}");
}

pub async fn list(session: &Session, args: &ListArgs, time: Time) -> Result<u8> {
    let mut all = session.monitors().await?;
    all.retain(|one| {
        let removed = !one["removedAt"].is_null();
        match args.state {
            Some(State::Removed) => removed,
            Some(State::Active) => !removed && one["enabled"] == true,
            Some(State::Paused) => !removed && one["enabled"] == false,
            None => !removed,
        }
    });
    if let Some(health) = args.health {
        let wanted = match health {
            Health::Healthy => "healthy",
            Health::Unhealthy => "unhealthy",
            Health::Unknown => "unknown",
        };
        all.retain(|one| one["health"] == wanted);
    }
    if args.collection.is_some() || args.environment.is_some() {
        let files = session.files()?;
        if let Some(typed) = &args.collection {
            let id = session::collection(&files, typed)?;
            all.retain(|one| runs_inside(&files, one, &id));
        }
        if let Some(typed) = &args.environment {
            let id = session::environment(&files, typed)?;
            all.retain(|one| one["environment"] == id.as_str());
        }
    }
    if matches!(args.sort, Sort::Next) {
        all.sort_by_key(|one| one["nextAt"].as_i64().unwrap_or(i64::MAX));
    }
    all.truncate(args.limit.unwrap_or(usize::MAX));
    if args.json {
        show::json(&Value::Array(all))?;
        return Ok(0);
    }
    if all.is_empty() {
        said("Không có monitor nào. Tạo bằng: s1post monitor create --collection <TÊN>");
        return Ok(0);
    }
    let head = [
        "TÊN",
        "LỊCH",
        "TRÊN MÁY NÀY",
        "SỨC KHỎE",
        "LƯỢT CUỐI",
        "LƯỢT TỚI",
        "ID",
    ];
    let mut rows = vec![head.map(str::to_owned).to_vec()];
    rows.extend(all.iter().map(|one| {
        vec![
            name_of(one),
            show::schedule(&one["schedule"]),
            show::state(one).to_owned(),
            show::health(&one["health"]).to_owned(),
            time.of(&one["last"]["at"]),
            time.of(&one["nextAt"]),
            id_of(one).to_owned(),
        ]
    }));
    print(table(&rows).as_bytes())?;
    for one in all.iter().filter(|one| !one["problem"].is_null()) {
        line(&format!(
            "{}: {}",
            name_of(one),
            show::text(&one["problem"])
        ))?;
    }
    Ok(0)
}

fn runs_inside(files: &Workspace, monitor: &Value, collection: &str) -> bool {
    let targets = monitor["targets"].as_array().into_iter().flatten();
    targets
        .filter_map(Value::as_str)
        .any(|id| files.lineage(id).iter().any(|entry| entry.id == collection))
}

pub async fn get(session: &Session, args: &OneArgs, time: Time) -> Result<u8> {
    let monitor = session.monitor(&args.monitor, true).await?;
    if !monitor["removedAt"].is_null() {
        match args.json {
            true => show::json(&json!({ "monitor": monitor }))?,
            false => line(&format!(
                "\"{}\" đã xóa lúc {}. Lấy lại bằng: s1post monitor restore {}",
                name_of(&monitor),
                time.of(&monitor["removedAt"]),
                id_of(&monitor)
            ))?,
        }
        return Ok(0);
    }
    let id = json!({ "id": id_of(&monitor) });
    let file = session.call("monitor.read", id.clone()).await?;
    let problems = session.call("monitor.check", id.clone()).await?;
    let changes = session.call("monitor.changes", id).await?;
    if args.json {
        show::json(&json!({
            "monitor": monitor,
            "doc": file["doc"],
            "vaultCopies": file["vaultCopies"],
            "problems": problems,
            "changes": changes,
        }))?;
        return Ok(0);
    }
    let files = session.files()?;
    let named = |id: &Value| {
        let entry = id.as_str().and_then(|id| files.get(id).ok());
        entry.map_or_else(
            || "(không còn nữa)".into(),
            |entry| clean(entry.doc.name()).into_owned(),
        )
    };
    let targets = monitor["targets"].as_array().into_iter().flatten();
    let targets: Vec<String> = targets.map(&named).collect();
    let environment = match monitor["environment"].is_null() {
        true => "không dùng".into(),
        false => named(&monitor["environment"]),
    };
    let mut rows = vec![
        ("Tên", name_of(&monitor)),
        ("ID", id_of(&monitor).to_owned()),
        ("File", show::text(&monitor["path"])),
        ("Chạy", targets.join(", ")),
        ("Environment", environment),
        ("Lịch", show::schedule(&monitor["schedule"])),
        ("Trên máy này", show::state(&monitor).to_owned()),
        ("Sức khỏe", show::health(&monitor["health"]).to_owned()),
    ];
    if monitor["last"].is_object() {
        let last = &monitor["last"];
        let what = format!(
            "{}, {}",
            time.of(&last["at"]),
            show::outcome(&last["outcome"])
        );
        rows.push(("Lượt cuối", what));
    }
    if !monitor["nextAt"].is_null() {
        rows.push(("Lượt tới", time.of(&monitor["nextAt"])));
    }
    if monitor["running"] == true {
        rows.push(("Đang chạy", "có".into()));
    }
    let rows: Vec<Vec<String>> = rows
        .into_iter()
        .map(|(key, value)| vec![format!("{key}:"), value])
        .collect();
    print(table(&rows).as_bytes())?;

    let mut wrong: Vec<String> = vec![];
    if !monitor["problem"].is_null() {
        wrong.push(show::text(&monitor["problem"]));
    }
    let problems = problems.as_array().into_iter().flatten();
    wrong.extend(problems.map(|problem| show::text(&problem["text"])));
    if !wrong.is_empty() {
        line("Cần xem:")?;
        for text in wrong {
            line(&format!("  - {text}"))?;
        }
    }
    let listed = |key: &str| {
        let requests = changes[key].as_array().into_iter().flatten();
        let names: Vec<String> = requests
            .map(|request| match show::text(&request["name"]) {
                name if name.is_empty() => show::text(&request["id"]),
                name => name,
            })
            .collect();
        names.join(", ")
    };
    for (key, said) in [
        ("added", "Request mới, monitor chưa chạy"),
        ("removed", "Request đã xóa"),
    ] {
        let names = listed(key);
        if !names.is_empty() {
            line(&format!("{said}: {names}"))?;
        }
    }
    Ok(0)
}

fn caller(trigger: &Value) -> &'static str {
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
        return one_run(session, number, failed_only, json, time).await;
    }
    let typed = args.monitor.as_deref().unwrap_or_default();
    let monitor = session.monitor(typed, true).await?;
    let mut params = json!({ "id": id_of(&monitor), "limit": args.limit });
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
    let points = session.call("monitor.points", params).await?;
    if args.json {
        show::json(&points)?;
        return Ok(0);
    }
    let points = points.as_array().cloned().unwrap_or_default();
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
    Ok(0)
}

/// Lượt mang số này, cùng monitor của nó.
async fn find_run(session: &Session, number: i64) -> Result<(Value, Value)> {
    for monitor in session.monitors().await? {
        let params =
            json!({ "id": id_of(&monitor), "before": number.saturating_add(1), "limit": 1 });
        let found = session.call("monitor.points", params).await?;
        if found[0]["id"] == number {
            return Ok((monitor, found[0].clone()));
        }
    }
    bail!("workspace này không có lượt số {number}")
}

/// Từng request của lượt, từ chi tiết còn giữ, không thì từ bản gọn của lượt.
async fn requests(session: &Session, point: &Value) -> Result<Vec<Value>> {
    if let Some(run) = point["run"].as_i64() {
        let opened = session.call("run.open", json!({ "run": run })).await;
        // Chi tiết của lượt cũ đã được dọn.
        if let Ok(opened) = opened {
            let params = json!({ "run": run, "from": 0, "limit": 2000 });
            let rows = session.call("run.rows", params).await?;
            let rows = rows.as_array().cloned().unwrap_or_default();
            let named = |row: &Value| {
                let at = row["item"].as_u64().unwrap_or_default() as usize;
                json!({
                    "name": opened["items"][at]["name"],
                    "iteration": row["iteration"],
                    "status": row["status"],
                    "elapsed": row["elapsed"].as_f64().map(|millis| millis.round() as u64),
                    "outcome": row["outcome"],
                    "problem": row["problem"],
                })
            };
            return Ok(rows.iter().map(named).collect());
        }
    }
    let files = session.files()?;
    let items = point["items"].as_array().into_iter().flatten();
    Ok(items
        .map(|item| {
            let entry = item[0].as_str().and_then(|id| files.get(id).ok());
            json!({
                "name": entry.map(|entry| entry.doc.name().to_owned()),
                "iteration": 0,
                "status": item[1],
                "elapsed": item[2],
                "outcome": item[3],
                "problem": Value::Null,
            })
        })
        .collect())
}

async fn one_run(
    session: &Session,
    number: i64,
    failed_only: bool,
    json: bool,
    time: Time,
) -> Result<u8> {
    let (monitor, point) = find_run(session, number).await?;
    let mut requests = requests(session, &point).await?;
    if failed_only {
        requests.retain(|one| one["outcome"] != "passed" && one["outcome"] != "skipped");
    }
    if json {
        show::json(&json!({ "monitor": id_of(&monitor), "point": point, "requests": requests }))?;
        return Ok(0);
    }
    line(&format!(
        "{}, lượt số {number}: {}, {} ({})",
        name_of(&monitor),
        show::outcome(&point["outcome"]),
        time.of(&point["at"]),
        caller(&point["trigger"])
    ))?;
    let note = show::text(&point["note"]);
    if !note.is_empty() {
        line(&note)?;
    }
    let rows: Vec<Vec<String>> = requests
        .iter()
        .map(|one| {
            let outcome = match one["outcome"] == "skipped" {
                true => "bỏ qua",
                false => show::outcome(&one["outcome"]),
            };
            let status = one["status"].as_u64();
            vec![
                format!("  {}", show::text(&one["name"])),
                status.map_or_else(|| "-".into(), |status| status.to_string()),
                show::millis(&one["elapsed"]),
                outcome.to_owned(),
                show::text(&one["problem"]).replace('\n', " "),
            ]
        })
        .collect();
    print(table(&rows).as_bytes())?;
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
        requests.truncate(args.limit);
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

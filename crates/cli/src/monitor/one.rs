//! Một lượt đã chạy, tới từng request: test, console và lỗi của script.

use anyhow::{Result, bail};
use serde_json::{Value, json};

use super::{
    read::caller,
    session::{Session, id_of, name_of},
    show::{self, Time, line, table},
};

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

/// Một giá trị script đưa cho console, viết trên một dòng.
fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Test, console và lỗi script của một request. Bí mật trong đó đã được che lúc ghi.
async fn detail(session: &Session, run: i64, seq: &Value) -> Result<Value> {
    let view = session
        .call("run.item", json!({ "run": run, "seq": seq }))
        .await?;
    let all = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let tests: Vec<Value> = all(&view["report"]["tests"])
        .iter()
        .map(|test| {
            json!({ "name": test["name"], "state": test["state"], "message": test["message"] })
        })
        .collect();
    let console: Vec<String> = all(&view["lines"])
        .iter()
        .filter_map(|line| match line["type"].as_str()? {
            "log" => Some(
                all(&line["values"])
                    .iter()
                    .map(shown)
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
            "warning" => Some(shown(&line["text"])),
            "retried" => Some(format!("gửi lại vì {}", shown(&line["problem"]))),
            _ => None,
        })
        .collect();
    let errors: Vec<String> = all(&view["report"]["scriptErrors"])
        .iter()
        .map(|error| format!("{}: {}", shown(&error["name"]), shown(&error["message"])))
        .collect();
    Ok(json!({ "tests": tests, "console": console, "errors": errors }))
}

/// Mọi dòng của lần chạy, đọc từng trang: lần chạy nhiều vòng có hàng nghìn dòng.
async fn rows(session: &Session, run: i64) -> Result<Vec<Value>> {
    const PAGE: usize = 500;
    let mut all: Vec<Value> = vec![];
    loop {
        let after = all.last().and_then(|row| row["seq"].as_u64());
        let from = after.map_or(0, |seq| seq + 1);
        let params = json!({ "run": run, "from": from, "limit": PAGE });
        let Value::Array(page) = session.call("run.rows", params).await? else {
            return Ok(all);
        };
        let last = page.len() < PAGE;
        all.extend(page);
        if last {
            return Ok(all);
        }
    }
}

/// Từng request của lượt, từ chi tiết còn giữ, không thì từ bản gọn của lượt.
async fn requests(session: &Session, point: &Value) -> Result<Vec<Value>> {
    if let Some(run) = point["run"].as_i64() {
        let opened = session.call("run.open", json!({ "run": run })).await;
        // Chi tiết của lượt cũ đã được dọn.
        if let Ok(opened) = opened {
            let mut found = vec![];
            for row in rows(session, run).await? {
                let at = row["item"].as_u64().unwrap_or_default() as usize;
                let mut one = detail(session, run, &row["seq"]).await?;
                one["name"] = opened["items"][at]["name"].clone();
                one["iteration"] = row["iteration"].clone();
                one["status"] = row["status"].clone();
                one["elapsed"] = json!(row["elapsed"].as_f64().map(|millis| millis.round() as u64));
                one["outcome"] = row["outcome"].clone();
                one["problem"] = row["problem"].clone();
                found.push(one);
            }
            return Ok(found);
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
                "tests": [],
                "console": [],
                "errors": [],
            })
        })
        .collect())
}

fn outcome(value: &Value) -> &'static str {
    match value == "skipped" {
        true => "bỏ qua",
        false => show::outcome(value),
    }
}

/// Những dòng nằm dưới một request: từng test, rồi console và lỗi script.
fn below(request: &Value) -> Vec<String> {
    let all = |key: &str| request[key].as_array().cloned().unwrap_or_default();
    let mut lines = vec![];
    for test in all("tests") {
        let state = match test["state"].as_str() {
            Some("failed") => "hỏng",
            Some("skipped") => "bỏ qua",
            _ => "đạt",
        };
        let why = match test["message"].as_str() {
            Some(message) => format!(" ({message})"),
            None => String::new(),
        };
        lines.push(format!("{state}: {}{why}", show::text(&test["name"])));
    }
    let said = |key: &str, head: &str| {
        all(key)
            .iter()
            .map(|one| format!("{head}: {}", show::text(one)))
            .collect::<Vec<_>>()
    };
    lines.extend(said("console", "console"));
    lines.extend(said("errors", "script lỗi"));
    // Chữ từ server không được tự xuống dòng để giả làm một dòng của báo cáo.
    lines
        .iter()
        .map(|one| format!("      {}", crate::text::clean(one).replace('\n', " ")))
        .collect()
}

pub async fn one_run(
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
            let status = one["status"].as_u64();
            vec![
                format!("  {}", show::text(&one["name"])),
                status.map_or_else(|| "-".into(), |status| status.to_string()),
                show::millis(&one["elapsed"]),
                outcome(&one["outcome"]).to_owned(),
                show::text(&one["problem"]).replace('\n', " "),
            ]
        })
        .collect();
    let several = requests
        .iter()
        .any(|one| one["iteration"].as_u64() > Some(0));
    let mut shown_iteration = None;
    for (row, request) in table(&rows).lines().zip(&requests) {
        let iteration = request["iteration"].as_u64().filter(|_| several);
        if let Some(iteration) = iteration.filter(|now| shown_iteration != Some(*now)) {
            line(&format!("Vòng {}", iteration + 1))?;
            shown_iteration = Some(iteration);
        }
        line(row)?;
        for under in below(request) {
            line(&under)?;
        }
    }
    Ok(0)
}

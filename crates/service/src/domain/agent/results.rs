//! Past sends and runs, and the results of the agent's own sends, which are kept in memory so
//! `read_result` works with history off.

use std::{
    collections::{BTreeMap, VecDeque},
    time::Duration,
};

use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    outward::Outward,
    run::{Reply, route},
};
use crate::{
    ctx::Ctx,
    domain::{
        request::report::{SendReport, TestState},
        sync,
    },
    space::lock,
};

/// The head of a body shown with a send.
pub(super) const HEAD: usize = 4000;
/// Failures listed from one run.
const FAILURES: usize = 100;

fn said(error: crate::ApiError) -> String {
    error.message
}

/// Results of the agent's own sends kept at once.
const MOST: usize = 50;

#[derive(Clone)]
pub(super) struct Stored {
    pub workspace: String,
    /// The request sent, when the agent sent it just now.
    pub item: Option<String>,
    pub report: SendReport,
    pub console: Vec<String>,
}

#[derive(Default)]
pub(super) struct Kept(VecDeque<(String, Stored)>);

impl Kept {
    pub fn put(&mut self, id: String, stored: Stored) {
        self.0.push_back((id, stored));
        while self.0.len() > MOST {
            self.0.pop_front();
        }
    }

    /// The newest send of a request by any agent.
    pub fn latest(&self, item: &str, workspace: &str) -> Option<SendReport> {
        let mine = |one: &&(String, Stored)| {
            one.1.workspace == workspace && one.1.item.as_deref() == Some(item)
        };
        self.0
            .iter()
            .rev()
            .find(mine)
            .map(|one| one.1.report.clone())
    }

    pub fn get(&self, id: &str, workspace: &str) -> Option<Stored> {
        let mine = |one: &&(String, Stored)| one.0 == id && one.1.workspace == workspace;
        self.0.iter().find(mine).map(|one| one.1.clone())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ListResults {
    kind: String,
    item: Option<String>,
    #[serde(default)]
    failed: bool,
    cursor: Option<String>,
}

/// Results listed at once.
const LISTED: usize = 30;

pub(super) async fn list_results(ctx: &Ctx, list: ListResults) -> Result<Reply, String> {
    let before = match &list.cursor {
        Some(text) => Some(text.parse().map_err(|_| "that cursor is not from here")?),
        None => None,
    };
    let (rows, next) = match &*list.kind {
        "send" => past_sends(ctx, list.item.as_deref(), list.failed, before).await?,
        "run" => past_runs(ctx, list.failed, before).await?,
        other => return Err(format!("kind must be send or run, not {other}")),
    };
    let mut told = json!({ "results": rows });
    if let Some(next) = next {
        told["cursor"] = json!(next.to_string());
    }
    Ok(Reply::Data(told))
}

/// Rows and where the next page starts.
type Page = (Vec<Value>, Option<i64>);

async fn past_sends(
    ctx: &Ctx,
    item: Option<&str>,
    failed: bool,
    mut before: Option<i64>,
) -> Result<Page, String> {
    let mut rows = vec![];
    // Failures may be far apart, so look on until the page is full.
    loop {
        let mut params = json!({ "limit": 200 });
        if let Some(item) = item {
            params["item"] = json!(item);
        }
        if let Some(before) = before {
            params["before"] = json!(before);
        }
        let found = route(ctx, "history.list", params).await?;
        let found = found.as_array().cloned().unwrap_or_default();
        if found.is_empty() {
            return Ok((rows, None));
        }
        for row in found {
            let bad = row["status"].as_u64().is_none_or(|status| status >= 400);
            if !failed || bad {
                if rows.len() == LISTED {
                    return Ok((rows, before));
                }
                rows.push(json!({
                    "id": format!("send:{}", row["id"]),
                    "at": row["at"],
                    "item": row["item"],
                    "name": row["name"],
                    "method": row["method"],
                    "url": row["url"],
                    "status": row["status"],
                    "error": row["error"],
                }));
            }
            before = row["id"].as_i64();
        }
    }
}

async fn past_runs(ctx: &Ctx, failed: bool, before: Option<i64>) -> Result<Page, String> {
    let found = route(ctx, "run.list", json!({})).await?;
    let mut rows = vec![];
    let mut last = None;
    for run in found.as_array().into_iter().flatten() {
        let bad = run["counts"]["failed"] != 0 || run["counts"]["errors"] != 0;
        let is_next = before.is_none_or(|id| run["id"].as_i64() < Some(id));
        if !is_next || (failed && !bad) {
            continue;
        }
        if rows.len() == LISTED {
            return Ok((rows, last));
        }
        last = run["id"].as_i64();
        rows.push(json!({
            "id": format!("run:{}", run["id"]),
            "at": run["at"],
            "name": run["name"],
            "state": run["state"],
            "counts": run["counts"],
        }));
    }
    Ok((rows, None))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReadResult {
    id: String,
    part: Option<String>,
    path: Option<String>,
    item: Option<String>,
    offset: Option<usize>,
}

pub(super) async fn read_result(ctx: &Ctx, asked: ReadResult) -> Result<Reply, String> {
    let part = asked.part.clone().unwrap_or_else(|| "summary".into());
    let gone = || format!("there is no result {}", asked.id);
    let (kind, number) = asked.id.split_once(':').ok_or_else(gone)?;
    match kind {
        "res" | "send" => {
            let stored = stored_send(ctx, &asked.id).await?;
            send_part(ctx, &stored, &part, &asked).await
        }
        "conflict" => conflict(ctx, number).await,
        "run" => {
            let run: i64 = number.parse().map_err(|_| gone())?;
            run_part(ctx, run, &part, &asked).await
        }
        _ => Err(gone()),
    }
}

/// One send: the agent's own, kept in memory, or one from history.
pub(super) async fn stored_send(ctx: &Ctx, id: &str) -> Result<Stored, String> {
    let gone = || format!("there is no result {id}");
    let workspace = ctx.space().map_err(said)?.id.clone();
    if id.starts_with("res:") {
        let stored = lock(&ctx.app.agents().results).get(id, &workspace);
        return stored.ok_or_else(gone);
    }
    let number: i64 = id
        .strip_prefix("send:")
        .and_then(|number| number.parse().ok())
        .ok_or_else(gone)?;
    let opened = route(ctx, "history.open", json!({ "id": number })).await?;
    let report: SendReport =
        serde_json::from_value(opened["report"].clone()).map_err(|error| error.to_string())?;
    Ok(Stored {
        workspace,
        item: None,
        report,
        console: vec![],
    })
}

/// The text of a response body, or why there is none.
pub(super) fn body_of(ctx: &Ctx, report: &SendReport) -> Result<String, String> {
    let response = ctx.app.responses().get(&report.id);
    let response = response.ok_or("the body is not kept; send the request again")?;
    match std::str::from_utf8(&response.body) {
        Ok(text) => Ok(text.to_owned()),
        Err(_) => Err(format!(
            "the body is not text ({}, {} bytes)",
            response.mime,
            response.body.len()
        )),
    }
}

fn head(text: &str, offset: usize, most: usize) -> (String, Option<usize>) {
    let mut chars = text.chars().skip(offset);
    let part: String = chars.by_ref().take(most).collect();
    let more = chars.next().map(|_| offset + most);
    (part, more)
}

/// One send, with the start of what the server answered in its own marked block.
pub(super) fn summary(outward: &Outward, report: &SendReport) -> Value {
    let response = report.response.as_ref().map(|response| {
        json!({
            "status": response.status,
            "reason": response.reason,
            "type": response.mime,
            "bytes": response.size,
        })
    });
    let tests: Vec<Value> = report
        .tests
        .iter()
        .map(|test| {
            let state = match test.state {
                TestState::Passed => "passed",
                TestState::Failed => "failed",
                TestState::Skipped => "skipped",
            };
            json!({
                "name": outward.server(&test.name),
                "state": state,
                "message": test.message.as_deref().map(|text| outward.server(text)),
            })
        })
        .collect();
    let problems: Vec<String> = report
        .script_errors
        .iter()
        .map(|problem| outward.server(&problem.message))
        .collect();
    let url = report.hops.first().map(|hop| hop.url.as_str());
    json!({
        "state": report.state,
        "url": url.map(|url| outward.text(url)),
        "response": response,
        "milliseconds": report.hops.iter().map(|hop| hop.timings.total).sum::<f64>().round(),
        "error": report.error.as_ref().map(|error| outward.server(&error.message)),
        "tests": tests,
        "scriptErrors": problems,
        "visualizer": match (&report.visualizer, problems.is_empty()) {
            (Some(_), _) => "set",
            (None, true) => "none",
            (None, false) => "error",
        },
        "warnings": report.warnings,
    })
}

async fn send_part(
    ctx: &Ctx,
    stored: &Stored,
    part: &str,
    asked: &ReadResult,
) -> Result<Reply, String> {
    let outward = Outward::new(ctx).await.map_err(said)?;
    let report = &stored.report;
    let headers = |pairs: &[crate::domain::request::report::Pair]| -> Vec<Value> {
        pairs
            .iter()
            .map(|pair| json!({ "name": pair.name, "value": outward.header(&pair.name, &pair.value) }))
            .collect()
    };
    Ok(match part {
        "summary" => Reply::Data(summary(&outward, report)),
        "tests" => Reply::Data(json!({ "tests": summary(&outward, report)["tests"] })),
        "failures" => {
            let told = summary(&outward, report);
            let failed: Vec<&Value> = told["tests"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|test| test["state"] == "failed")
                .collect();
            Reply::Data(json!({
                "tests": failed, "error": told["error"], "scriptErrors": told["scriptErrors"],
            }))
        }
        "console" => Reply::Data(json!({
            "lines": stored.console.iter().map(|line| outward.server(line)).collect::<Vec<_>>(),
        })),
        "request" => {
            let sent: Vec<Value> = report
                .hops
                .iter()
                .map(|hop| {
                    json!({
                        "method": hop.method,
                        "url": outward.server(&hop.url),
                        "headers": headers(&hop.headers),
                        "body": hop.body.text.as_deref().map(|text| outward.server(text)),
                    })
                })
                .collect();
            Reply::Data(json!({ "sent": sent }))
        }
        "headers" => {
            let response = report.response.as_ref().ok_or("there was no response")?;
            Reply::Data(json!({ "headers": headers(&response.headers) }))
        }
        "shape" => {
            let body = body_of(ctx, report)?;
            let shape: BTreeMap<String, Vec<String>> = apivo_inspect::shape::of_json(&body);
            Reply::Data(json!({ "keys": shape }))
        }
        "body" => {
            let mut body = outward.server(&body_of(ctx, report)?);
            if let Some(path) = &asked.path {
                let limit = Duration::from_secs(5);
                body = apivo_inspect::jsonpath::filter(&body, path, limit)
                    .map_err(|error| error.message)?
                    .text;
            }
            let offset = asked.offset.unwrap_or(0);
            let (text, more) = head(&body, offset, apivo_agent::tools::PAGE - 1000);
            Reply::Fenced(json!({ "offset": offset, "nextOffset": more }), text)
        }
        other => return Err(format!("there is no part {other}")),
    })
}

/// Two versions of one item from two machines, secrets covered. The user picks between them.
async fn conflict(ctx: &Ctx, id: &str) -> Result<Reply, String> {
    let open = sync::covered_questions(ctx.clone()).await.map_err(said)?;
    let found = open
        .as_array()
        .into_iter()
        .flatten()
        .find(|one| one["id"] == id)
        .ok_or("that conflict is already settled")?;
    let meta = json!({
        "name": found["name"],
        "kind": found["kind"],
        "differs": found["fields"],
        "otherBy": found["by"],
        "next": "Explain the difference. The user chooses in the app; you cannot settle it.",
    });
    let versions = format!(
        "in use here:\n{}\nthe other version:\n{}",
        found["current"].as_str().unwrap_or_default(),
        found["other"].as_str().unwrap_or_default()
    );
    Ok(Reply::Fenced(meta, versions))
}

async fn run_part(ctx: &Ctx, run: i64, part: &str, asked: &ReadResult) -> Result<Reply, String> {
    let opened = route(ctx, "run.open", json!({ "run": run })).await?;
    let rows = route(
        ctx,
        "run.rows",
        json!({ "run": run, "from": 0, "limit": 5000 }),
    )
    .await?;
    let rows = rows.as_array().cloned().unwrap_or_default();
    let items = &opened["items"];
    let name_of = |row: &Value| {
        let at = row["item"].as_u64().unwrap_or_default() as usize;
        items[at].clone()
    };
    let failed: Vec<Value> = rows
        .iter()
        .filter(|row| row["outcome"] != "passed" && row["outcome"] != "skipped")
        .take(FAILURES)
        .map(|row| {
            let item = name_of(row);
            json!({
                "seq": row["seq"],
                "iteration": row["iteration"],
                "request": item["name"],
                "id": item["id"],
                "status": row["status"],
                "tests": format!("{} of {} passed", row["passed"], row["tests"]),
                "why": row["error"],
            })
        })
        .collect();
    let Some(wanted) = &asked.item else {
        let entry = &opened["entry"];
        return Ok(Reply::Data(json!({
            "id": format!("run:{run}"),
            "state": entry["state"],
            "counts": entry["counts"],
            "failures": failed,
        })));
    };
    let row = rows.iter().find(|row| {
        let item = name_of(row);
        let seq = row["seq"].as_u64().map(|seq| seq.to_string());
        seq.as_deref() == Some(wanted) || item["id"] == **wanted || item["name"] == **wanted
    });
    let row = row.ok_or_else(|| format!("the run has no request {wanted}"))?;
    let detail = route(ctx, "run.item", json!({ "run": run, "seq": row["seq"] })).await?;
    let report: SendReport =
        serde_json::from_value(detail["report"].clone()).map_err(|error| error.to_string())?;
    let console = detail["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .map(Value::to_string)
        .collect();
    let stored = Stored {
        workspace: ctx.space().map_err(said)?.id.clone(),
        item: None,
        report,
        console,
    };
    let part = match part {
        "failures" | "summary" => "summary",
        other => other,
    };
    send_part(ctx, &stored, part, asked).await
}

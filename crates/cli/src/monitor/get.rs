//! `monitor get`: settings, last run, next run and what needs fixing.

use anyhow::Result;
use s1post_core::plural;
use s1post_service::RUN_LIMITS;
use s1post_store::{Doc, Workspace};
use serde_json::{Value, json};

use super::{
    args::OneArgs,
    scripts,
    session::{Session, id_of, name_of, unreadable},
    show::{self, Time, line, table},
};
use crate::{output::print, text::clean};

pub async fn get(session: &Session, args: &OneArgs, time: Time) -> Result<u8> {
    let monitor = session.monitor(&args.monitor, true).await?;
    if !monitor["removedAt"].is_null() {
        match args.json {
            true => show::json(&json!({ "monitor": monitor }))?,
            false => line(&format!(
                "\"{}\" was deleted at {}. Restore it with: s1post monitor restore {}",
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
            || "(no longer exists)".into(),
            |entry| clean(entry.doc.name()).into_owned(),
        )
    };
    let targets = monitor["targets"].as_array().into_iter().flatten();
    let targets: Vec<String> = targets.map(&named).collect();
    let environment = match monitor["environment"].is_null() {
        true => "none".into(),
        false => named(&monitor["environment"]),
    };
    let mut rows = vec![
        ("Name", name_of(&monitor)),
        ("ID", id_of(&monitor).to_owned()),
        ("File", show::text(&monitor["path"])),
        ("Runs", targets.join(", ")),
        ("Environment", environment),
        ("Schedule", show::schedule(&monitor["schedule"])),
        ("On this machine", show::state(&monitor).to_owned()),
        ("Health", show::health(&monitor["health"]).to_owned()),
    ];
    if unreadable(&monitor).is_some() {
        rows.retain(|(key, _)| !["Runs", "Environment", "Schedule"].contains(key));
    }
    rows.extend(sources(&file["doc"]["run"], &files, named));
    rows.extend(sending(&file["doc"]));
    if monitor["last"].is_object() {
        let last = &monitor["last"];
        let what = format!(
            "{}, {}",
            time.of(&last["at"]),
            show::outcome(&last["outcome"])
        );
        rows.push(("Last run", what));
    }
    if !monitor["nextAt"].is_null() {
        rows.push(("Next run", time.of(&monitor["nextAt"])));
    }
    if monitor["running"] == true {
        rows.push(("Running", "yes".into()));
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
    let found = problems.as_array().cloned().unwrap_or_default();
    wrong.extend(found.iter().map(|problem| show::text(&problem["text"])));
    if !wrong.is_empty() {
        line("Needs attention:")?;
        for text in wrong {
            line(&format!("  - {text}"))?;
        }
    }
    let locked = problems_of(&found, "vaultLocked");
    if !locked.is_empty() {
        let keep: Vec<String> = locked
            .iter()
            .map(|one| format!("--keep \"{one}\""))
            .collect();
        line(&format!(
            "Keep a copy for the monitor: s1post monitor vault \"{}\" {}",
            name_of(&monitor),
            keep.join(" ")
        ))?;
    }
    let is_script = |problem: &Value| problem["kind"] == "script";
    if found.iter().any(is_script)
        && scripts::of(session, id_of(&monitor))
            .await?
            .iter()
            .any(scripts::is_waiting)
    {
        line(&format!(
            "Review and allow the scripts: s1post monitor vault \"{}\" --allow-scripts",
            name_of(&monitor)
        ))?;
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
        ("added", "New requests the monitor does not run"),
        ("removed", "Deleted requests"),
    ] {
        let names = listed(key);
        if !names.is_empty() {
            line(&format!("{said}: {names}"))?;
        }
    }
    Ok(0)
}

/// Which view each iteration takes its data from, and which mock answers instead of the real server.
fn sources(
    run: &Value,
    files: &Workspace,
    named: impl Fn(&Value) -> String,
) -> Vec<(&'static str, String)> {
    let mut found = vec![];
    if run["rows"].is_object() {
        let id = run["rows"]["dataset"].as_str().unwrap_or_default();
        let view = show::text(&run["rows"]["view"]);
        let entry = files.get(id).ok();
        let name = entry.and_then(|entry| match entry.doc.as_ref() {
            Doc::Dataset(doc) => {
                let view = doc.view(&view).map(|view| &view.name);
                let source = || {
                    let id = run["rows"]["view"].as_str()?;
                    doc.source(id).map(|source| &source.name)
                };
                view.or_else(source)
            }
            _ => None,
        });
        let view = name.map_or(view, |name| clean(name).into_owned());
        let dataset = named(&run["rows"]["dataset"]);
        found.push(("Dataset", format!("{dataset}, view {view}")));
    }
    for mock in run["mocks"].as_array().into_iter().flatten() {
        let scenario = match show::text(&mock["scenario"]) {
            name if name.is_empty() => name,
            name => format!(", scenario {name}"),
        };
        let what = format!(
            "{} answers instead of {}{scenario}",
            named(&mock["mock"]),
            show::text(&mock["url"])
        );
        found.push(("Mock", what));
    }
    found
}

/// Only what the monitor sets differently from the defaults.
fn sending(doc: &Value) -> Vec<(&'static str, String)> {
    let (run, send) = (&doc["run"], &doc["send"]);
    let number = |value: &Value| value.as_u64().filter(|number| *number > 0);
    let limit = number(&run["timeoutMs"]).map(|limit| {
        let limit = u32::try_from(limit).unwrap_or(u32::MAX);
        let kept = limit.clamp(*RUN_LIMITS.start(), *RUN_LIMITS.end());
        show::millis(&json!(kept))
    });
    let data = Some(show::text(&run["data"])).filter(|data| !data.is_empty());
    let off = |value: &Value, said: &str| (*value == false).then(|| said.to_owned());
    let set = [
        ("Data file", data),
        (
            "Iterations",
            number(&run["iterations"]).map(|number| number.to_string()),
        ),
        (
            "Retries",
            number(&run["retryTimes"]).map(|number| plural(number, "time")),
        ),
        ("Time limit", limit),
        (
            "Delay",
            number(&run["delayMs"]).map(|delay| show::millis(&json!(delay))),
        ),
        ("Certificates", off(&send["verifyTls"], "not verified")),
        ("Redirects", off(&send["followRedirects"], "not followed")),
        (
            "Missed runs",
            (doc["schedule"]["missed"] == "skip").then(|| "not caught up".to_owned()),
        ),
    ];
    set.into_iter()
        .filter_map(|(key, value)| Some((key, value?)))
        .collect()
}

/// The names listed in problems of this kind.
fn problems_of(found: &[Value], kind: &str) -> Vec<String> {
    let of_kind = found.iter().filter(|problem| problem["kind"] == kind);
    of_kind
        .flat_map(|problem| problem["names"].as_array().into_iter().flatten())
        .map(show::text)
        .collect()
}

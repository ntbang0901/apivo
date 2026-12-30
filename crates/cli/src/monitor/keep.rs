//! Keeps time: in the foreground, through the operating system, or for a single tick.

use apivo_core::plural;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use anyhow::Result;
use apivo_local::{DbError, home::HomeError, now};
use apivo_service::{App, AppEvent, Envelope};
use serde_json::{Value, json};

use super::{
    args::{BackgroundCommand, TickArgs, WatchArgs},
    session::{self, failed, id_of, name_of},
    show::{self, Time, line},
};
use crate::interrupt::Interrupts;

/// Only the workspaces mentioned, until stopped.
pub async fn watch(given: &[PathBuf], args: &WatchArgs, time: Time) -> Result<u8> {
    let roots = match given.is_empty() {
        true => vec![session::workspace_root(None)?],
        false => given
            .iter()
            .map(|root| session::workspace_root(Some(root)))
            .collect::<Result<_>>()?,
    };
    let app = session::app()?;
    let mut watched = HashSet::new();
    let mut also = vec![];
    let mut names = HashMap::new();
    let mut scheduled = 0;
    for root in roots {
        let workspace = app
            .attach(&std::path::absolute(root)?)
            .await
            .map_err(failed)?;
        for monitor in &note_names(&app, &workspace, &mut names).await? {
            let cron = monitor["schedule"]["cron"].as_str().unwrap_or_default();
            if cron.is_empty() || !monitor["removedAt"].is_null() {
                continue;
            }
            if monitor["enabled"] == true {
                scheduled += 1;
            } else if args.all {
                scheduled += 1;
                also.push((workspace.clone(), id_of(monitor).to_owned()));
            }
        }
        watched.insert(workspace);
    }
    session::unlock(&app).await?;
    let mut events = app.events();
    let mut stop = Interrupts::listen()?;
    app.watch_only(Some(watched.clone()), also);
    if !app.own_clock().map_err(failed)? {
        line(
            "The app or another process is already running the schedules. This command waits and \
             takes over when it stops.",
        )?;
    }
    app.keep_time();
    match scheduled {
        0 => line(
            "No monitor is active yet. Add --all to also run monitors that are not active on this machine.",
        )?,
        count => line(&format!(
            "Running the schedules of {}. Press Ctrl-C to stop.",
            plural(count, "monitor")
        ))?,
    }
    loop {
        let event = tokio::select! {
            interrupt = stop.next() => return Ok(interrupt.code()),
            event = events.next() => event,
        };
        match event {
            Some(Envelope {
                workspace: Some(workspace),
                event: AppEvent::MonitorRan { monitor, point },
            }) if watched.contains(&workspace) => {
                let point = serde_json::to_value(point)?;
                // A monitor created after this command started is not in the list yet.
                if !names.contains_key(&monitor) {
                    note_names(&app, &workspace, &mut names).await?;
                }
                let name = names.get(&monitor).cloned().unwrap_or(monitor);
                let note = show::text(&point["note"]);
                let note = match note.is_empty() {
                    true => note,
                    false => format!(". {note}"),
                };
                line(&format!(
                    "{} {name}: {}{note}",
                    time.of(&point["at"]),
                    show::outcome(&point["outcome"])
                ))?;
            }
            Some(_) => {}
            None => return Ok(0),
        }
    }
}

/// Records the names of every monitor of the workspace into `names` and returns them.
async fn note_names(
    app: &App,
    workspace: &str,
    names: &mut HashMap<String, String>,
) -> Result<Vec<Value>> {
    // `monitor.list` only sees files already read, so read them again first.
    app.call(Some(workspace), "workspace.reload", json!({}))
        .await
        .map_err(failed)?;
    let all = app.call(Some(workspace), "monitor.list", json!({})).await;
    let all = all.map_err(failed)?.as_array().cloned().unwrap_or_default();
    names.extend(
        all.iter()
            .map(|monitor| (id_of(monitor).to_owned(), name_of(monitor))),
    );
    Ok(all)
}

pub async fn background(command: &BackgroundCommand) -> Result<u8> {
    let (method, args) = match command {
        BackgroundCommand::On(args) => ("background.on", args),
        BackgroundCommand::Off(args) => ("background.off", args),
        BackgroundCommand::Status(args) => ("background.status", args),
    };
    let app = session::app()?;
    let status = app.call(None, method, json!({})).await.map_err(failed)?;
    if args.json {
        show::json(&status)?;
    } else {
        describe(&status)?;
    }
    // Cron only calls at the start of the next minute, so no call yet is not a failure.
    let silent = method == "background.on" && status["running"] != true;
    Ok(u8::from(silent && status["file"] != "crontab"))
}

fn describe(status: &Value) -> Result<()> {
    line(
        match (&status["supported"], &status["on"], &status["running"]) {
            (Value::Bool(false), ..) => "This machine cannot run in the background.",
            (_, Value::Bool(true), Value::Bool(true)) => {
                "Background runs are on, and the operating system has called in the last few minutes."
            }
            (_, Value::Bool(true), _) => {
                "Background runs are installed, but the operating system has not called yet."
            }
            _ => "Background runs are off.",
        },
    )?;
    if status["on"] == true {
        line("The machine has to be awake for schedules to run.")?;
    }
    let file = show::text(&status["file"]);
    if !file.is_empty() {
        line(&format!("Installed file: {file}"))?;
    }
    let note = show::text(&status["note"]);
    if !note.is_empty() {
        line(&note)?;
    }
    Ok(())
}

pub async fn tick(args: &TickArgs) -> Result<u8> {
    let options = match session::options() {
        // The earlier version is open until the user restarts it, and runs the schedules itself.
        Err(error) if matches!(error.downcast_ref(), Some(HomeError::InUse)) => return Ok(0),
        options => options?,
    };
    let app = match App::start_beside(options) {
        Ok(app) => app,
        // A newer app has upgraded the data; schedules are its job now, not an error to report every minute.
        Err(error) if error.message == DbError::Newer.to_string() => return Ok(0),
        Err(error) => return Err(failed(error)),
    };
    app.tick(args.at.unwrap_or_else(now))
        .await
        .map_err(failed)?;
    Ok(0)
}

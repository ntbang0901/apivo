//! Creates, edits, pauses, deletes and restores monitors.

use anyhow::{Context, Result, bail};
use s1post_store::MonitorDoc;
use serde_json::{Value, json};

use super::{
    args::{CreateArgs, DeleteArgs, OneArgs, Settings, UpdateArgs},
    flags::apply,
    run,
    session::{Session, id_of, name_of, unreadable},
    show::{self, Time, line},
};
use crate::ask::{self, Answer};

/// How far the schedule can run on this machine, so the creator does not assume it runs while asleep.
async fn when_it_runs(session: &Session, monitor: &Value, time: Time) -> Result<()> {
    if monitor["schedule"]["cron"]
        .as_str()
        .unwrap_or_default()
        .is_empty()
    {
        return line("The schedule is empty, so it only runs on demand.");
    }
    if monitor["enabled"] != true {
        return line("Not scheduled on this machine yet. Turn it on with: s1post monitor resume");
    }
    line(&format!("Next run: {}", time.of(&monitor["nextAt"])))?;
    let background = session.call("background.status", json!({})).await?;
    line(match background["on"] == true {
        true => "The machine has to be awake for the schedule to run.",
        false => {
            "The schedule only runs while the app is open. To run with the app closed too: s1post monitor background on"
        }
    })
}

pub async fn create(session: &Session, args: CreateArgs, time: Time) -> Result<u8> {
    let files = session.files()?;
    let mut doc = MonitorDoc::default();
    apply(&mut doc, &args.settings, &files)?;
    let Some(first) = doc.targets.first() else {
        bail!("choose what the monitor runs with --collection or -i");
    };
    if doc.name.is_empty() {
        files.get(first)?.doc.name().clone_into(&mut doc.name);
    }
    let params = json!({ "doc": doc, "enable": !args.disabled });
    let saved = session.call("monitor.save", params).await?;
    if !args.json {
        let path = show::text(&saved["path"]);
        line(&format!(
            "Created monitor \"{}\" ({}), saved at {path}",
            name_of(&saved),
            id_of(&saved)
        ))?;
        when_it_runs(session, &saved, time).await?;
    }
    let point = match args.no_run_now {
        true => None,
        false => Some(run::once(session, id_of(&saved), None).await?),
    };
    if args.json {
        show::json(&json!({ "monitor": saved, "run": point }))?;
    } else if let Some(point) = &point {
        line("Trial run:")?;
        run::report(&files, point)?;
    }
    Ok(point.as_ref().map_or(0, run::code))
}

pub async fn update(session: &Session, args: UpdateArgs) -> Result<u8> {
    let UpdateArgs {
        one,
        settings,
        clear_items,
        clear_environment,
    } = args;
    if settings == Settings::default() && !clear_items && !clear_environment {
        bail!("nothing to change. See the flags with: s1post monitor update --help");
    }
    let monitor = session.monitor(&one.monitor, false).await?;
    if let Some(problem) = unreadable(&monitor) {
        bail!("the monitor file cannot be read, so it cannot be edited yet: {problem}");
    }
    let params = json!({ "id": id_of(&monitor) });
    let file = session.call("monitor.read", params).await?;
    let mut doc: MonitorDoc =
        serde_json::from_value(file["doc"].clone()).context("cannot read the monitor")?;
    let files = session.files()?;
    let mut picked = apply(&mut doc, &settings, &files)?;
    if clear_items && settings.collection.is_none() {
        let first = doc
            .targets
            .first()
            .context("this monitor has nothing left to run")?;
        let top = files.lineage(first);
        let top = top
            .last()
            .context("the item this monitor runs no longer exists")?
            .id
            .clone();
        doc.targets = vec![top];
        doc.run.order = vec![];
        picked = Some(0);
    }
    if clear_environment {
        doc.run.environment = None;
    }
    // With what runs unchanged, keep the fixed request list as is.
    let pin = match picked {
        Some(items) => Some(items > 1),
        None => doc.known.is_empty().then_some(false),
    };
    let params = json!({
        "id": id_of(&monitor),
        "doc": doc,
        "revision": file["revision"],
        "pin": pin,
    });
    let saved = session.call("monitor.save", params).await?;
    match one.json {
        true => show::json(&saved)?,
        false => line(&format!("Updated monitor \"{}\"", name_of(&saved)))?,
    }
    Ok(0)
}

pub async fn enable(session: &Session, args: &OneArgs, on: bool) -> Result<u8> {
    let monitor = session.monitor(&args.monitor, false).await?;
    let params = json!({ "id": id_of(&monitor), "on": on });
    let saved = session.call("monitor.enable", params).await?;
    if args.json {
        show::json(&saved)?;
    } else if !on {
        line(&format!(
            "Paused \"{}\" on this machine. Other machines sharing the workspace are unchanged.",
            name_of(&saved)
        ))?;
    } else if let Some(problem) = unreadable(&saved) {
        line(&format!(
            "Resumed \"{}\", but its file cannot be read, so it cannot run yet: {problem}",
            name_of(&saved)
        ))?;
    } else if saved["schedule"]["cron"]
        .as_str()
        .unwrap_or_default()
        .is_empty()
    {
        line(&format!(
            "Resumed \"{}\", but its schedule is empty, so it only runs on demand.",
            name_of(&saved)
        ))?;
    } else {
        line(&format!(
            "\"{}\" now runs on schedule on this machine.",
            name_of(&saved)
        ))?;
    }
    Ok(0)
}

pub async fn delete(session: &Session, args: &DeleteArgs) -> Result<u8> {
    let monitor = session.monitor(&args.one.monitor, true).await?;
    let name = name_of(&monitor);
    if !monitor["removedAt"].is_null() {
        line(&format!("\"{name}\" is already deleted."))?;
        return Ok(0);
    }
    if !args.yes {
        match ask::line(&format!("Delete monitor \"{name}\"? [y/N]: ")).await {
            Answer::Typed(typed) if ask::agreed(&typed) => {}
            Answer::Nobody => bail!("cannot ask for confirmation here; add --yes to delete"),
            _ => {
                line("Nothing deleted.")?;
                return Ok(0);
            }
        }
    }
    let params = json!({ "id": id_of(&monitor) });
    session.call("monitor.remove", params).await?;
    match args.one.json {
        true => show::json(&json!({ "id": id_of(&monitor), "removed": true }))?,
        false => line(&format!(
            "Deleted \"{name}\". Restore it with: s1post monitor restore {}",
            id_of(&monitor)
        ))?,
    }
    Ok(0)
}

pub async fn restore(session: &Session, args: &OneArgs) -> Result<u8> {
    let monitor = session.removed_monitor(&args.monitor).await?;
    let params = json!({ "id": id_of(&monitor) });
    let saved = session.call("monitor.restore", params).await?;
    match args.json {
        true => show::json(&saved)?,
        false => line(&format!(
            "Monitor \"{}\" is restored, {} on this machine.",
            name_of(&saved),
            show::state(&saved)
        ))?,
    }
    Ok(0)
}

//! Runs once, right now.

use s1post_core::plural;
use std::{
    env,
    process::{Command, Stdio},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use s1post_store::Workspace;
use serde_json::{Value, json};

use super::{
    args::RunNowArgs,
    session::{Session, failed, id_of, name_of, unlock},
    show::{self, line},
};
use crate::{output::print, text::clean};

/// The branch and commit the run came from, under GitHub or GitLab CI.
fn origin() -> String {
    let set = |name: &str| env::var(name).ok().filter(|value| !value.is_empty());
    let branch = set("GITHUB_REF_NAME").or_else(|| set("CI_COMMIT_REF_NAME"));
    let commit = set("GITHUB_SHA").or_else(|| set("CI_COMMIT_SHA"));
    let branch = branch.map(|branch| format!("branch {branch}"));
    let commit =
        commit.map(|commit| format!("commit {}", commit.chars().take(8).collect::<String>()));
    let known: Vec<String> = branch.into_iter().chain(commit).collect();
    known.join(", ")
}

fn millis(limit: Duration) -> u32 {
    u32::try_from(limit.as_millis()).unwrap_or(u32::MAX)
}

/// Runs and waits. A monitor that is not active still runs.
pub async fn once(session: &Session, monitor: &str, limit: Option<Duration>) -> Result<Value> {
    unlock(&session.app).await?;
    let done = session
        .app
        .run_monitor(&session.workspace, monitor, origin(), limit.map(millis))
        .await
        .map_err(failed)?;
    Ok(serde_json::to_value(done)?)
}

pub fn code(point: &Value) -> u8 {
    u8::from(point["outcome"] != "passed")
}

/// The result of a run, with the failed requests.
pub fn report(files: &Workspace, point: &Value) -> Result<()> {
    let number = |key: &str| point[key].as_u64().unwrap_or_default();
    let mut head = format!("Result: {}. ", show::outcome(&point["outcome"]));
    if number("requests") == 0 {
        head.push_str("No request was sent.");
    } else {
        head += &plural(number("requests"), "request");
        if number("bad") > 0 {
            head += &format!(" ({} failed)", number("bad"));
        }
        if number("tests") > 0 {
            head += &format!(", {}", plural(number("tests"), "test"));
        }
        if number("testsFailed") > 0 {
            head += &format!(" ({} failed)", number("testsFailed"));
        }
        head += &format!(", {}", show::millis(&point["elapsed"]));
    }
    line(&head)?;
    let mut rows = vec![];
    for item in point["items"].as_array().into_iter().flatten() {
        if item[3] == "passed" {
            continue;
        }
        let entry = item[0].as_str().and_then(|id| files.get(id).ok());
        let name = entry.map_or_else(
            || show::text(&item[0]),
            |entry| clean(entry.doc.name()).into_owned(),
        );
        let status = item[1].as_u64();
        let status = status.map_or_else(|| "-".into(), |status| status.to_string());
        rows.push(vec![
            format!("  {name}"),
            status,
            show::millis(&item[2]),
            show::outcome(&item[3]).to_owned(),
        ]);
    }
    if !rows.is_empty() {
        print(show::table(&rows).as_bytes())?;
    }
    let note = show::text(&point["note"]);
    if !note.is_empty() {
        line(&note)?;
    }
    Ok(())
}

/// Spawns a process that keeps running after this command exits.
fn detach(session: &Session, monitor: &str, limit: Option<Duration>) -> Result<()> {
    let program = env::current_exe().context("cannot tell where s1post is")?;
    let mut command = Command::new(program);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        // The program bundled with the app is only the `s1post` command when called by that name. Its own group so
        // Ctrl-C in the terminal does not stop the run.
        command.arg0("s1post").process_group(0);
    }
    command
        .args(["monitor", "run", monitor, "-x", "--workspace"])
        .arg(&session.root);
    if let Some(limit) = limit {
        command
            .arg("--timeout")
            .arg(format!("{}ms", limit.as_millis()));
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("cannot start the background process")?;
    Ok(())
}

pub async fn run(session: &Session, args: &RunNowArgs) -> Result<u8> {
    let monitor = session.monitor(&args.one.monitor, false).await?;
    if args.detached {
        // Nobody sees the errors of the detached process, so report what is already known.
        if monitor["running"] == true {
            bail!("this monitor is already running");
        }
        unlock(&session.app).await?;
        detach(session, id_of(&monitor), args.timeout)?;
        match args.one.json {
            true => show::json(&json!({ "id": id_of(&monitor), "started": true }))?,
            false => line(&format!(
                "Started \"{}\". See the result with: s1post monitor runs {}",
                name_of(&monitor),
                id_of(&monitor)
            ))?,
        }
        return Ok(0);
    }
    let point = once(session, id_of(&monitor), args.timeout).await?;
    match args.one.json {
        true => show::json(&point)?,
        false => report(&session.files()?, &point)?,
    }
    Ok(if args.suppress_exit_code {
        0
    } else {
        code(&point)
    })
}

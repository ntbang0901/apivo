//! `s1post mock stop` and `delete`.

use std::{
    env,
    time::{Duration, Instant},
};

use anyhow::{Result, bail};
use s1post_mock::{running, running::Running};
use s1post_shared::trash;
use s1post_store::Workspace;
use serde_json::json;

use super::{
    manage::{Declined, open, report, running_of},
    say,
};
use crate::{
    args::{DeleteMockArgs, StopMockArgs},
    ask::{self, Answer},
    machine,
    serving::{known_space, real},
    vault,
};

/// Waits until every mock in `found` has left the registry.
async fn gone(found: &[Running], within: Duration) -> Result<bool> {
    let data = machine::data_dir()?;
    let started = Instant::now();
    loop {
        let listed = running::listed(&data);
        if found.iter().all(|one| !listed.contains(one)) {
            return Ok(true);
        }
        if started.elapsed() >= within {
            return Ok(false);
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        // Removes the row of a program that died before it could.
        running::all(&data).await;
    }
}

/// Kills an `s1post mock run` process that will not stop by itself.
#[cfg(unix)]
async fn end_process(one: &Running) -> Result<bool> {
    use rustix::process::{Pid, Signal, kill_process};

    // The process ID may have been given to another program.
    let is_same = one.started.is_some() && running::started_at(one.pid) == one.started;
    if !one.command || !is_same {
        return Ok(false);
    }
    let pid = i32::try_from(one.pid).ok().and_then(Pid::from_raw);
    let Some(pid) = pid else { return Ok(false) };
    for signal in [Signal::TERM, Signal::KILL] {
        kill_process(pid, signal).ok();
        for _ in 0..20 {
            if running::started_at(one.pid) != one.started {
                return Ok(true);
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    Ok(false)
}

#[cfg(not(unix))]
async fn end_process(_: &Running) -> Result<bool> {
    Ok(false)
}

/// `true` when the process had to be killed.
async fn stop_all(found: &[Running], within: Duration) -> Result<bool> {
    for one in found {
        running::ask_to_stop(one).await;
    }
    if gone(found, within).await? {
        return Ok(false);
    }
    let data = machine::data_dir()?;
    let listed = running::listed(&data);
    for one in found.iter().filter(|one| listed.contains(one)) {
        if !one.command {
            bail!("the mock is running in the app and will not stop, stop it there");
        }
        if !end_process(one).await? {
            bail!("could not stop process {} running the mock", one.pid);
        }
        let _ = std::fs::remove_file(data.join("running").join(format!("{}.json", one.port)));
    }
    Ok(true)
}

pub async fn stop(args: StopMockArgs) -> Result<u8> {
    let done = async {
        let (space, id) = open(&args.mock)?;
        let data = machine::data_dir()?;
        running::all(&data).await;
        // A mock that hangs before answering must be stoppable too.
        let found: Vec<Running> = running::listed(&data)
            .into_iter()
            .filter(|one| one.mock == id && real(&one.workspace) == real(space.root()))
            .collect();
        let within = Duration::from_secs(args.timeout.into());
        let forced = !found.is_empty() && stop_all(&found, within).await?;
        let first = found.first();
        if args.json {
            say(&json!({
                "wasRunning": first.is_some(),
                "forced": forced,
                "pid": first.map(|one| one.pid),
                "port": first.map(|one| one.port),
            })
            .to_string());
            return Ok(());
        }
        let name = space.get(&id)?.doc.name().to_owned();
        match first {
            None => say(&format!("Mock \"{name}\" is not running")),
            Some(one) if forced => say(&format!(
                "Mock \"{name}\" did not stop by itself, so process {} was killed",
                one.pid
            )),
            Some(one) => say(&format!("Stopped mock \"{name}\" on port {}", one.port)),
        }
        Ok(())
    };
    report(args.json, done.await)
}

/// Moves the mock to the app's trash. `false` when the app never opened this workspace.
fn throw_away(space: &mut Workspace, id: &str) -> Result<bool> {
    let Some(db) = vault::open()? else {
        return Ok(false);
    };
    let manifest = space.manifest().id.clone();
    let Some(known) = known_space(&db, space.root(), &manifest) else {
        return Ok(false);
    };
    let folder = trash::folder(&machine::data_dir()?, &known.id);
    let (thrown, failure) = trash::throw(space, &[id.to_owned()], &folder);
    trash::record(&db, &known.id, &thrown)?;
    match failure {
        Some(error) => Err(error.into()),
        None => Ok(true),
    }
}

async fn confirmed(name: &str) -> Result<()> {
    let prompt = format!("Permanently delete mock \"{name}\"? [y/N]: ");
    match ask::line(&prompt).await {
        Answer::Typed(typed) if ask::agreed(&typed) => Ok(()),
        Answer::Nobody => Err(Declined(
            "the app has not opened this workspace, so there is no trash and deleting is permanent. Add --yes if you are sure"
                .into(),
        )
        .into()),
        _ => Err(Declined("kept the mock".into()).into()),
    }
}

pub async fn delete(args: DeleteMockArgs) -> Result<u8> {
    let done = async {
        let (mut space, id) = open(&args.mock)?;
        let name = space.get(&id)?.doc.name().to_owned();
        let running = running_of(space.root(), &id).await?;
        stop_all(&running, Duration::from_secs(5)).await?;
        let trashed = throw_away(&mut space, &id)?;
        if !trashed {
            if !args.yes {
                confirmed(&name).await?;
            }
            let scratch = env::temp_dir().join(format!("s1post-delete-{}", running::new_token()));
            space.remove(&id, &scratch)?;
            let _ = std::fs::remove_dir_all(scratch);
        }
        if args.json {
            say(&json!({ "name": name, "trashed": trashed }).to_string());
        } else if trashed {
            say(&format!("Moved mock \"{name}\" to the app's trash"));
        } else {
            say(&format!("Deleted mock \"{name}\""));
        }
        Ok(())
    };
    report(args.json, done.await)
}

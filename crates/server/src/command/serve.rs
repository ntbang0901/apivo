use std::{
    io::{self, Write as _},
    path::Path,
    time::Duration,
};

use crate::{Surroundings, config::Config, door::error::Trouble, invite::Invite, log::Log};

/// Docker starts a stopped container again at once, over and over; one that ran for ten seconds is
/// no longer held back longer each time. It is also how soon a server notices that `setup` is done.
const BEFORE_LOOKING_AGAIN: Duration = Duration::from_secs(15);

pub async fn serve(data: &Path) -> Result<(), Trouble> {
    if !super::is_set_up(data)? {
        return not_yet(data).await;
    }
    let config = Config::load(data)?;
    // Register before opening the port, or an early signal would kill the process outright.
    let stop = stop_signal()?;
    let log = Log::kept_in(data);
    let around = Surroundings {
        log: log.clone(),
        ..Surroundings::default()
    };
    let running = crate::start(data, config.clone(), around).await?;
    log.line(serde_json::json!({
        "listening": running.address().to_string(),
        "address": config.address(),
        "invite": Invite::of(data, &config)?.link,
    }));
    stop.await;
    running.stop().await;
    Ok(())
}

/// No port is opened without an owner. Under Compose the container also stays up for a while, so it
/// is not started again every few moments until someone runs `setup`.
async fn not_yet(data: &Path) -> Result<(), Trouble> {
    let compose = super::compose_service().is_some();
    let then = if compose {
        ", then: docker compose up -d"
    } else {
        ""
    };
    let missing = Trouble::conflict(&format!(
        "{} has not been set up yet. No port was opened. Run: {}{then}",
        data.display(),
        super::typed_once(data, "setup")
    ));
    if !compose {
        return Err(missing);
    }
    let stop = stop_signal()?;
    let _ = writeln!(io::stderr(), "Error: {missing}");
    tokio::select! {
        () = stop => Ok(()),
        () = tokio::time::sleep(BEFORE_LOOKING_AGAIN) => {
            Err(Trouble::conflict("still not set up; starting again to look"))
        }
    }
}

#[cfg(unix)]
fn stop_signal() -> Result<impl Future<Output = ()>, Trouble> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    Ok(async move {
        tokio::select! {
            _ = term.recv() => {}
            _ = interrupt.recv() => {}
        }
    })
}

#[cfg(not(unix))]
fn stop_signal() -> Result<impl Future<Output = ()>, Trouble> {
    Ok(async {
        let _ = tokio::signal::ctrl_c().await;
    })
}

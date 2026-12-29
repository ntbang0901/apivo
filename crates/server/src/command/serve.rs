use std::path::Path;

use crate::{Surroundings, config::Config, door::error::Trouble, invite::Invite, log::Log};

pub async fn serve(data: &Path) -> Result<(), Trouble> {
    if !super::is_set_up(data)? {
        let then = match super::compose_service() {
            Some(_) => ", then: docker compose up -d",
            None => "",
        };
        return Err(Trouble::conflict(&format!(
            "{} has not been set up yet. No port was opened. Run: {}{then}",
            data.display(),
            super::typed_once(data, "setup")
        )));
    }
    let config = Config::load(data)?;
    // Register before opening the port, or an early signal would kill the process outright.
    let stop = stop_signal()?;
    let running = crate::start(data, config.clone(), Surroundings::default()).await?;
    Log::stdout().line(serde_json::json!({
        "listening": running.address().to_string(),
        "address": config.address(),
        "invite": Invite::of(data, &config)?.link,
    }));
    stop.await;
    running.stop().await;
    Ok(())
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

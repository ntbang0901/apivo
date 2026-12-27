use std::path::Path;

use crate::{Surroundings, config::Config, door::error::Trouble, invite::Invite, log::Log};

pub async fn serve(data: &Path) -> Result<(), Trouble> {
    if !super::is_set_up(data)? {
        return Err(Trouble::conflict(&format!(
            "{} chưa được chuẩn bị, chạy s1post-server setup trước",
            data.display()
        )));
    }
    let config = Config::load(data)?;
    // Đăng ký trước khi mở cổng, kẻo tín hiệu tới sớm giết ngang tiến trình.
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

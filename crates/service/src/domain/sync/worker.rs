//! Background tasks: one sync task per connected workspace, one listening task per server.

use std::{sync::Arc, time::Duration};

use s1post_remote::RemoteError;
use tokio::{
    sync::watch,
    time::{Instant, sleep, timeout_at},
};

use super::{
    round::{self, Outcome},
    session::Session,
    state::{StopReason, publish},
};
use crate::{ApiError, app::WeakApp, domain::remote::connect, settings::SyncListen};

/// Send after this long quiet following the last edit.
const QUIET: Duration = Duration::from_millis(1500);
/// Continuous editing does not wait longer than this.
const LONGEST: Duration = Duration::from_secs(10);
/// In case a notification is missed.
const EVERY: Duration = Duration::from_secs(300);
const POLL: Duration = Duration::from_secs(30);
const HELD: Duration = Duration::from_secs(25);

/// 1, 2, 4… up to 300 seconds, plus 20% jitter so a whole office does not reconnect at once.
fn backoff(failures: u32) -> Duration {
    let base = Duration::from_secs(1 << failures.saturating_sub(1).min(8)).min(EVERY);
    let random =
        std::hash::BuildHasher::hash_one(&std::collections::hash_map::RandomState::new(), 0);
    base + base * u32::try_from(random % 200).unwrap_or(0) / 1000
}

pub(crate) async fn work(weak: WeakApp, session: Arc<Session>) {
    let mut news: Option<watch::Receiver<u64>> = None;
    let mut failures = 0;
    let mut due = true;
    loop {
        let Some(app) = weak.upgrade() else { break };
        if session.is_closed() {
            break;
        }
        let Some(space) = app
            .space(&session.workspace)
            .filter(|space| !space.is_unused())
        else {
            break;
        };
        let Ok(Some(link)) = app.db().sync_link(&session.workspace) else {
            break;
        };
        if news.is_none() {
            news = Some(app.sync().watch(&app, &link.remote));
        }
        if let Err(error) = session.recheck_removals(&app, &space).await {
            note(&app, &error);
        }
        let status = session.status();
        let may_run = !link.paused
            && !status.signed_out
            && (status.stopped.is_none() || status.stopped == Some(StopReason::Failed))
            && link.mode != "manual";
        if due && may_run {
            session.set_status(|status| status.working = true);
            publish(&app, &session);
            let done = round::run(&app, &space, &session).await;
            session.set_status(|status| status.working = false);
            match done {
                Ok(Outcome::Done) => failures = 0,
                Ok(_) | Err(_) => failures += 1,
            }
        }
        if let Err(error) = session.count_pending(&app, &space).await {
            note(&app, &error);
        }
        publish(&app, &session);
        let delay = if failures > 0 {
            backoff(failures)
        } else {
            EVERY
        };
        // Does not hold the app while waiting, so it can close.
        drop((app, space));
        let heard = async {
            match &mut news {
                Some(news) => drop(news.changed().await),
                None => std::future::pending().await,
            }
        };
        due = true;
        tokio::select! {
            () = session.wake.notified() => {}
            () = session.local.notified() => settle(&session).await,
            () = heard => {}
            () = sleep(delay) => {}
        }
    }
    session.set_status(|status| status.working = false);
    if let Some(app) = weak.upgrade() {
        app.sync().drop_session(&session);
    }
}

async fn settle(session: &Session) {
    let latest = Instant::now() + LONGEST;
    while Instant::now() < latest {
        let quiet = (Instant::now() + QUIET).min(latest);
        if timeout_at(quiet, session.local.notified()).await.is_err() {
            break;
        }
    }
}

fn note(app: &crate::App, error: &ApiError) {
    app.diary()
        .note(&format!("sync: {}", crate::diary::scrub(&error.message)));
}

/// Waits for news from one server and wakes the workspaces connected to it.
pub(crate) async fn watch(weak: WeakApp, remote: String, news: watch::Sender<u64>) {
    let mut tag = String::new();
    let mut failures = 0;
    while news.receiver_count() > 0 {
        let Some(app) = weak.upgrade() else { break };
        let poll = app.settings().sync_listen == SyncListen::Poll;
        let found = connect(&app, &remote);
        drop(app);
        let Ok((server, _)) = found else {
            tokio::select! {
                () = sleep(POLL) => continue,
                () = news.closed() => break,
            }
        };
        let asked = async {
            if poll {
                sleep(POLL).await;
            }
            server
                .changes(&tag, if poll { Duration::ZERO } else { HELD })
                .await
        };
        let answer = tokio::select! {
            answer = asked => answer,
            () = news.closed() => break,
        };
        match answer {
            Ok(feed) => {
                // Reconnecting is news too: send what was waiting.
                if feed.tag != tag || failures > 0 {
                    tag = feed.tag;
                    news.send_modify(|count| *count += 1);
                }
                failures = 0;
            }
            Err(RemoteError::NoKey(_)) => {
                news.send_modify(|count| *count += 1);
                sleep(POLL).await;
            }
            Err(_) => {
                failures += 1;
                sleep(backoff(failures)).await;
            }
        }
    }
}

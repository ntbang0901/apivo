//! Change notification: a client leaves a question hanging, and the server answers when there is
//! something new it may see.

use std::{sync::Arc, time::Duration};

use apivo_access::{Caller, Denied};
use apivo_wire::{Feed, Head};
use schemars::JsonSchema;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::{
    sync::{broadcast, watch},
    time::{Instant, sleep, sleep_until},
};

use crate::{
    data::{Changes, epoch},
    door::{Call, Endpoint, error::Trouble},
    random,
    sync::workspaces,
};

const LONGEST_WAIT: u64 = 25;
/// Gathers changes that come close together into one answer.
const GATHER: Duration = Duration::from_millis(300);

pub struct Hub {
    news: broadcast::Sender<Arc<Changes>>,
    stopping: watch::Sender<bool>,
}

impl Default for Hub {
    fn default() -> Self {
        Self {
            news: broadcast::channel(256).0,
            stopping: watch::channel(false).0,
        }
    }
}

impl Hub {
    pub fn publisher(&self) -> Box<dyn Fn(Changes) + Send> {
        let news = self.news.clone();
        Box::new(move |changes| {
            // Nobody is waiting, so never mind.
            let _ = news.send(Arc::new(changes));
        })
    }

    /// Number of questions hanging.
    pub fn waiting(&self) -> usize {
        self.news.receiver_count()
    }

    pub fn stop(&self) {
        self.stopping.send_replace(true);
    }

    pub fn stopping(&self) -> watch::Receiver<bool> {
        self.stopping.subscribe()
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct Asked {
    /// The mark received last time, only copied back.
    #[serde(default)]
    tag: String,
    /// Seconds willing to wait, 25 at most.
    #[serde(default)]
    wait: u64,
}

pub fn endpoints() -> Vec<Endpoint> {
    vec![Endpoint::session(
        axum::http::Method::GET,
        "/api/v1/changes",
        "Wait for changes in your workspaces",
        changes,
    )]
}

async fn changes(call: Call, who: Caller, asked: Asked) -> Result<Feed, Trouble> {
    let mut news = call.app.changes.news.subscribe();
    let mut stopping = call.app.changes.stopping();
    let deadline = Instant::now() + Duration::from_secs(asked.wait.min(LONGEST_WAIT));
    loop {
        let now = look(&call).await?;
        // A call that hangs for a while still counts as being there.
        call.app.presence.heard(&who.account, call.app.clock.now());
        if now.tag != asked.tag || Instant::now() >= deadline || *stopping.borrow() {
            return Ok(now);
        }
        loop {
            tokio::select! {
                said = news.recv() => match said {
                    Ok(changes) if !concerns(&changes, &who, &now) => {}
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => break,
                    Err(broadcast::error::RecvError::Closed) => return Ok(now),
                },
                () = sleep_until(deadline) => return Ok(now),
                _ = stopping.changed() => return Ok(now),
            }
        }
        sleep(GATHER).await;
        while news.try_recv().is_ok() {}
    }
}

fn concerns(changes: &Changes, who: &Caller, now: &Feed) -> bool {
    changes.everyone
        || changes.accounts.contains(&who.account)
        || changes.credentials.contains(&who.credential)
        || now
            .workspaces
            .iter()
            .any(|head| changes.workspaces.contains(&head.id))
}

/// Read again from the start, the key included: a key revoked meanwhile gets a 401 on the waiting
/// request.
async fn look(call: &Call) -> Result<Feed, Trouble> {
    call.read(|db, access, who| {
        let ids: Vec<String> = db
            .prepare_cached("SELECT id FROM workspace WHERE removed_at IS NULL ORDER BY id")?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut text = epoch::current(db)?;
        let mut heads = vec![];
        for id in ids {
            match access.enter(who, &id) {
                Ok(_) => {}
                Err(Denied::Broken(error)) => return Err(Trouble::Internal(error)),
                Err(_) => continue,
            }
            let (seq, _) = workspaces::visible(db, access.now, who, &id)?;
            text += &format!("\n{id}:{seq}:{}", access.view(who, &id));
            heads.push(Head { id, seq });
        }
        Ok(Feed {
            tag: random::hex(&Sha256::digest(text.as_bytes())[..8]),
            workspaces: heads,
        })
    })
    .await
}

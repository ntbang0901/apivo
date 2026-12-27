//! Báo có thay đổi: máy khách treo một câu hỏi, có gì mới họ được thấy thì server trả lời.

use std::{sync::Arc, time::Duration};

use s1post_access::{Caller, Denied};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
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
/// Gom các thay đổi liền nhau thành một lần trả lời.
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
            // Không ai đang chờ thì thôi.
            let _ = news.send(Arc::new(changes));
        })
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
    /// Dấu nhận được lần trước, chỉ chép lại.
    #[serde(default)]
    tag: String,
    /// Số giây chịu chờ, tối đa 25.
    #[serde(default)]
    wait: u64,
}

#[derive(Serialize, JsonSchema)]
pub struct Mark {
    id: String,
    /// Số lớn nhất của phần tử hay câu hỏi mà người hỏi thấy được.
    seq: i64,
}

#[derive(Serialize, JsonSchema)]
pub struct Feed {
    tag: String,
    workspaces: Vec<Mark>,
}

pub fn endpoints() -> Vec<Endpoint> {
    vec![Endpoint::session(
        axum::http::Method::GET,
        "/api/v1/changes",
        "Chờ có gì mới trong các workspace của mình",
        changes,
    )]
}

async fn changes(call: Call, who: Caller, asked: Asked) -> Result<Feed, Trouble> {
    let mut news = call.app.changes.news.subscribe();
    let mut stopping = call.app.changes.stopping();
    let deadline = Instant::now() + Duration::from_secs(asked.wait.min(LONGEST_WAIT));
    loop {
        let now = look(&call).await?;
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
            .any(|mark| changes.workspaces.contains(&mark.id))
}

/// Đọc lại từ đầu, kể cả khóa: khóa vừa bị thu thì câu đang chờ nhận 401.
async fn look(call: &Call) -> Result<Feed, Trouble> {
    call.read(|db, access, who| {
        let ids: Vec<String> = db
            .prepare_cached("SELECT id FROM workspace WHERE removed_at IS NULL ORDER BY id")?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut text = epoch::current(db)?;
        let mut marks = vec![];
        for id in ids {
            match access.enter(who, &id) {
                Ok(_) => {}
                Err(Denied::Broken(error)) => return Err(Trouble::Internal(error)),
                Err(_) => continue,
            }
            let (seq, _) = workspaces::visible(db, access.now, who, &id)?;
            text += &format!("\n{id}:{seq}:{}", access.view(who, &id));
            marks.push(Mark { id, seq });
        }
        Ok(Feed {
            tag: random::hex(&Sha256::digest(text.as_bytes())[..8]),
            workspaces: marks,
        })
    })
    .await
}

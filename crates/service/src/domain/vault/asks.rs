//! Những câu đang chờ người dùng trả lời: mở khóa két, hoặc cho script dùng két.

use std::{
    collections::BTreeMap,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;
use ts_rs::TS;

use crate::{
    ApiError, App, AppEvent,
    ctx::Ctx,
    domain::request::report::ScriptPhase,
    route::{Nothing, Route},
    space::lock,
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("vault.asks", waiting),
        Route::new("vault.answer", answer),
    ]
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct VaultAsk {
    pub id: u64,
    pub about: VaultAskAbout,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum VaultAskAbout {
    /// Request đang chờ, chưa gửi. Mở khóa bằng `vault.unlock` thì nó tự đi tiếp.
    Unlock {
        /// Mục đang cần.
        name: String,
    },
    Script {
        /// Tên collection, hoặc tên request khi nó không nằm trong collection nào.
        owner: String,
        /// Request không nằm trong collection nào.
        single: bool,
        /// Tên collection, folder hoặc request chứa script.
        place: String,
        /// Cả script, để người dùng đọc rồi mới quyết.
        source: String,
        phase: ScriptPhase,
        /// Request đang chạy.
        request: String,
        action: VaultAction,
        /// Mục đang cần đứng đầu, rồi tới những mục khác mà script này nhắc tới.
        names: Vec<String>,
        /// Nơi này đã được luôn cho phép, nhưng lúc đó chưa có script này.
        changed: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum VaultAction {
    Read,
    Write,
    Remove,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "VaultAnswer")]
pub(super) enum Answer {
    Once,
    Always,
    Deny,
}

/// Đủ để tải lại trang hoặc mở lại cửa sổ vừa đóng nhầm mà câu hỏi vẫn còn.
const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct Asks {
    last: AtomicU64,
    waiting: Mutex<BTreeMap<u64, Waiting>>,
    /// Lúc thấy một workspace không còn cửa sổ nào mở. Câu hỏi sau không phải đợi lại từ đầu, vì một
    /// lần chạy collection có thể hỏi cả trăm lần.
    alone_since: Mutex<BTreeMap<Option<String>, Instant>>,
}

struct Waiting {
    workspace: Option<String>,
    ask: VaultAsk,
    reply: oneshot::Sender<Answer>,
}

impl Asks {
    pub fn unlocked(&self) {
        let mut waiting = lock(&self.waiting);
        let ids: Vec<u64> = waiting
            .iter()
            .filter(|(_, one)| matches!(one.ask.about, VaultAskAbout::Unlock { .. }))
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some(one) = waiting.remove(&id) {
                let _ = one.reply.send(Answer::Once);
            }
        }
    }

    /// Xong khi không còn ai để trả lời.
    async fn abandoned(&self, app: &App, workspace: &Option<String>) {
        loop {
            if app.is_watched(workspace.as_deref()) {
                lock(&self.alone_since).remove(workspace);
            } else {
                let since = *lock(&self.alone_since)
                    .entry(workspace.clone())
                    .or_insert_with(Instant::now);
                if since.elapsed() >= PATIENCE {
                    return;
                }
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    fn answer(&self, id: u64, answer: Answer) {
        // Cửa sổ khác trả lời trước, hoặc lần gửi đã bị hủy.
        if let Some(one) = lock(&self.waiting).remove(&id) {
            let _ = one.reply.send(answer);
        }
    }
}

/// Lần gửi bị hủy giữa chừng thì câu hỏi cũng phải biến khỏi màn hình.
struct Pending<'a> {
    app: &'a App,
    workspace: Option<String>,
    id: u64,
}

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        lock(&self.app.vault().asks.waiting).remove(&self.id);
        let event = AppEvent::VaultAskClosed { id: self.id };
        self.app.emit(self.workspace.take(), event);
    }
}

/// Hỏi các cửa sổ đang mở workspace này. Không có ai nghe, hoặc cửa sổ cuối cùng đã đóng, thì coi
/// như từ chối.
pub(super) async fn ask(app: &App, workspace: Option<String>, about: VaultAskAbout) -> Answer {
    if !app.is_heard() {
        return Answer::Deny;
    }
    let asks = &app.vault().asks;
    let id = asks.last.fetch_add(1, Ordering::Relaxed) + 1;
    let ask = VaultAsk { id, about };
    let (reply, answered) = oneshot::channel();
    let waiting = Waiting {
        workspace: workspace.clone(),
        ask: ask.clone(),
        reply,
    };
    lock(&asks.waiting).insert(id, waiting);
    let _pending = Pending {
        app,
        workspace: workspace.clone(),
        id,
    };
    app.emit(workspace.clone(), AppEvent::VaultAsked { ask });
    tokio::select! {
        answer = answered => answer.unwrap_or(Answer::Deny),
        () = asks.abandoned(app, &workspace) => Answer::Deny,
    }
}

/// Các câu còn chờ, cho cửa sổ vừa mở hoặc vừa tải lại.
async fn waiting(ctx: Ctx, _: Nothing) -> Result<Vec<VaultAsk>, ApiError> {
    let here = ctx.space.as_ref().map(|space| &space.id);
    let asks = &ctx.app.vault().asks;
    // Cửa sổ này vừa mở: đóng nó lần nữa thì được đợi lại từ đầu.
    lock(&asks.alone_since).remove(&here.cloned());
    let waiting = lock(&asks.waiting);
    let mine = waiting
        .values()
        .filter(|one| one.workspace.as_ref() == here);
    Ok(mine.map(|one| one.ask.clone()).collect())
}

#[derive(Deserialize, TS)]
struct AnswerAsk {
    id: u64,
    answer: Answer,
}

async fn answer(ctx: Ctx, params: AnswerAsk) -> Result<(), ApiError> {
    ctx.app.vault().asks.answer(params.id, params.answer);
    Ok(())
}

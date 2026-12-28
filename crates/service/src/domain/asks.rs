//! Những câu đang chờ người dùng trả lời giữa lúc gửi: mở khóa két, cho script dùng két hay đọc
//! cookie của máy khác, hoặc điền câu hỏi của một request được gửi kèm.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::{
        Arc, Mutex, OnceLock, Weak,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use s1post_keystore::Step;
use s1post_runner::{Listener, Reveal};
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;
use ts_rs::TS;

use crate::{
    ApiError, App, AppEvent,
    ctx::Ctx,
    domain::{
        cookies::CookieReplies,
        keystore,
        request::{questions::Asked, report::ScriptPhase},
        vault::VaultReplies,
    },
    route::{Nothing, Route},
    space::lock,
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("asks.list", waiting),
        Route::new("asks.answer", answer),
    ]
}

/// Những gì người dùng đã trả lời trong một lần gửi hay một lần chạy, để không hỏi lại điều vừa hỏi.
/// Mọi collection của lần chạy đó và mọi request được gửi kèm dùng chung.
#[derive(Clone, Default)]
pub(crate) struct Replies {
    /// Lần chạy đang hỏi. Trống khi là một lần gửi.
    pub run: Arc<OnceLock<i64>>,
    pub vault: VaultReplies,
    pub cookies: CookieReplies,
    /// Câu trả lời cho những request được gửi kèm. `None` là người dùng không chịu trả lời.
    pub filled: Arc<tokio::sync::Mutex<HashMap<String, Option<String>>>>,
    pub overheard: Overheard,
}

impl Replies {
    /// Cho lần gửi mang tên này, để dòng console của kho ngoài nằm cùng nhóm với nó.
    pub fn of_send(send: &str) -> Self {
        let replies = Self::default();
        let _ = replies.vault.outside.send.set(send.to_owned());
        replies
    }
}

/// Bí mật mà request được gửi kèm đã dùng. Server có thể nhắc lại chúng trong response của request đang
/// chờ, nên nơi ghi kết quả của request đó cũng phải biết mà che.
#[derive(Clone, Default)]
pub(crate) struct Overheard(Arc<Mutex<Heard>>);

#[derive(Default)]
struct Heard {
    secrets: BTreeSet<String>,
    listeners: Vec<Weak<dyn Listener>>,
}

impl Overheard {
    /// Từ đây `listener` nghe mọi bí mật như vậy, kể cả những cái đã có từ trước.
    pub fn join(&self, listener: Arc<dyn Listener>) {
        let known = {
            let mut heard = lock(&self.0);
            heard.listeners.push(Arc::downgrade(&listener));
            heard.secrets.clone()
        };
        for secret in &known {
            listener.reveal(Reveal::Secret(secret));
        }
    }

    pub fn tell(&self, secret: &str) {
        let listeners: Vec<_> = {
            let mut heard = lock(&self.0);
            if !heard.secrets.insert(secret.to_owned()) {
                return;
            }
            heard.listeners.retain(|one| one.strong_count() > 0);
            heard.listeners.iter().filter_map(Weak::upgrade).collect()
        };
        for listener in listeners {
            listener.reveal(Reveal::Secret(secret));
        }
    }
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct Ask {
    pub id: u64,
    /// Lần chạy collection đang đứng đợi. `null` khi là một lần gửi.
    pub run: Option<i64>,
    pub about: AskAbout,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AskAbout {
    /// Request được gửi kèm, vì request khác cần response của nó, có câu phải điền.
    Questions {
        request: String,
        questions: Vec<Asked>,
    },
    /// Request đang chờ một kho ngoài. Đăng nhập xong bằng `keystore.signIn` hay `keystore.answer` thì
    /// nó tự đi tiếp.
    SignIn {
        /// ID của kết nối.
        store: String,
        store_name: String,
        /// Mục đang cần.
        item: String,
        step: Step,
    },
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
    /// Script đòi đọc cookie của máy khác máy request gửi tới. Các trường như của `Script`.
    Cookies {
        owner: String,
        single: bool,
        place: String,
        source: String,
        phase: ScriptPhase,
        request: String,
        host: String,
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

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "AskAnswer")]
pub(crate) enum Answer {
    Once,
    Always,
    Deny,
    /// Câu trả lời theo tên câu hỏi.
    Filled(HashMap<String, String>),
}

/// Đủ để tải lại trang hoặc mở lại cửa sổ vừa đóng nhầm mà câu hỏi vẫn còn.
const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(crate) struct Asks {
    last: AtomicU64,
    waiting: Mutex<BTreeMap<u64, Waiting>>,
    /// Lúc thấy một workspace không còn cửa sổ nào mở. Câu hỏi sau không phải đợi lại từ đầu, vì một
    /// lần chạy collection có thể hỏi cả trăm lần.
    alone_since: Mutex<BTreeMap<Option<String>, Instant>>,
}

struct Waiting {
    workspace: Option<String>,
    ask: Ask,
    reply: oneshot::Sender<Answer>,
}

impl Asks {
    pub fn unlocked(&self) {
        self.go_on(|about| matches!(about, AskAbout::Unlock { .. }));
    }

    /// Kết nối này vừa đăng nhập xong.
    pub fn signed_in(&self, id: &str) {
        self.go_on(|about| matches!(about, AskAbout::SignIn { store, .. } if store == id));
    }

    /// Những câu không còn gì để hỏi nữa.
    fn go_on(&self, done: impl Fn(&AskAbout) -> bool) {
        let mut waiting = lock(&self.waiting);
        let ids: Vec<u64> = waiting
            .iter()
            .filter(|(_, one)| done(&one.ask.about))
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
        lock(&self.app.asks().waiting).remove(&self.id);
        let event = AppEvent::AskClosed { id: self.id };
        self.app.emit(self.workspace.take(), event);
    }
}

/// Hỏi các cửa sổ đang mở workspace này. Không có ai nghe, hoặc cửa sổ cuối cùng đã đóng, thì coi
/// như từ chối. Monitor chạy một mình thì không hỏi, kể cả khi app đang mở.
pub(crate) async fn ask(ctx: &Ctx, replies: &Replies, about: AskAbout) -> Answer {
    let app = &ctx.app;
    let workspace = ctx.space.as_ref().map(|space| space.id.clone());
    if let Some(of) = ctx.monitor.as_ref().filter(|of| of.alone) {
        of.refuse(unanswered(&about));
        return Answer::Deny;
    }
    if !app.is_heard() {
        return Answer::Deny;
    }
    let asks = app.asks();
    let id = asks.last.fetch_add(1, Ordering::Relaxed) + 1;
    let run = replies.run.get().copied();
    let ask = Ask { id, run, about };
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
    app.emit(workspace.clone(), AppEvent::Asked { ask });
    tokio::select! {
        answer = answered => answer.unwrap_or(Answer::Deny),
        () = asks.abandoned(app, &workspace) => Answer::Deny,
    }
}

/// Vì sao lượt chạy không có người ngồi đó bị chặn ở câu này.
fn unanswered(about: &AskAbout) -> String {
    match about {
        AskAbout::Questions { request, questions } => {
            let names: Vec<&str> = questions.iter().map(|one| one.name.as_str()).collect();
            format!("{request} asks for {} when sending", names.join(", "))
        }
        AskAbout::SignIn {
            store_name, item, ..
        } => keystore::signed_out(store_name, item),
        AskAbout::Unlock { name } => format!("the vault is locked, so \"{name}\" is not available"),
        AskAbout::Script { place, names, .. } => format!(
            "the script of \"{place}\" is not yet always allowed to use \"{}\" from the vault",
            names.first().map(String::as_str).unwrap_or_default()
        ),
        AskAbout::Cookies { place, host, .. } => {
            format!(
                "the script of \"{place}\" is not yet always allowed to read cookies of {host}. Open the app, send that request and choose Always allow"
            )
        }
    }
}

/// Các câu còn chờ, cho cửa sổ vừa mở hoặc vừa tải lại.
async fn waiting(ctx: Ctx, _: Nothing) -> Result<Vec<Ask>, ApiError> {
    let here = ctx.space.as_ref().map(|space| &space.id);
    let asks = ctx.app.asks();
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
    ctx.app.asks().answer(params.id, params.answer);
    Ok(())
}

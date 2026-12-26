//! Script đọc cookie của máy khác máy request gửi tới thì hỏi người dùng, như khi script đòi đọc két.

use std::{
    collections::BTreeSet,
    fmt,
    sync::{Arc, Mutex},
};

use async_trait::async_trait;
use s1post_model::Collection;
use s1post_runner::{CookieGate, ScriptAsker};
use s1post_store::Scripts;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    domain::{
        asks::{Answer, AskAbout, Replies, ask},
        vault::{Owner, edited_scripts, scripts_in},
    },
    route::{Nothing, Route},
    space::lock,
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("cookies.grants", grants),
        Route::new("cookies.revoke", revoke),
    ]
}

/// Một máy mà script của một nơi được đọc cookie không cần hỏi.
#[derive(Serialize, TS)]
struct CookieGrantView {
    owner: String,
    name: String,
    host: String,
    at: i64,
}

async fn grants(ctx: Ctx, _: Nothing) -> Result<Vec<CookieGrantView>, ApiError> {
    let found = ctx.db().cookie_grants(&ctx.space()?.id)?;
    Ok(found
        .into_iter()
        .map(|grant| CookieGrantView {
            owner: grant.owner,
            name: grant.name,
            host: grant.host,
            at: grant.at,
        })
        .collect())
}

#[derive(Deserialize, TS)]
struct RevokeCookies {
    owner: String,
    host: String,
}

async fn revoke(ctx: Ctx, params: RevokeCookies) -> Result<(), ApiError> {
    let space = &ctx.space()?.id;
    ctx.db()
        .revoke_cookies(space, &params.owner, &params.host)?;
    ctx.emit(AppEvent::CookiesChanged);
    Ok(())
}

pub(crate) struct RunCookieGate {
    ctx: Ctx,
    owner: Owner,
    /// Mọi script của nơi này, để "luôn cho phép" là cho phép đúng những gì đang có.
    scripts: Vec<String>,
    replies: Replies,
}

/// Những gì người dùng đã trả lời về cookie trong lần gửi hay lần chạy này, nằm trong [`Replies`].
#[derive(Clone, Default)]
pub(crate) struct CookieReplies {
    said: Arc<Mutex<Said>>,
    /// Giữ suốt lúc hỏi, để nhiều nơi cùng cần thì chỉ hiện một câu.
    asking: Arc<tokio::sync::Mutex<()>>,
}

#[derive(Default)]
struct Said {
    allowed: BTreeSet<Permit>,
    denied: BTreeSet<Permit>,
}

/// Nơi nào, script nào, máy nào.
type Permit = (String, Arc<str>, String);

impl RunCookieGate {
    pub fn new(ctx: &Ctx, owner: Owner, collection: &Collection, replies: Replies) -> Self {
        Self {
            ctx: ctx.clone(),
            owner,
            scripts: scripts_in(collection),
            replies,
        }
    }

    fn permit(&self, asker: &ScriptAsker, host: &str) -> Permit {
        (self.owner.id.clone(), asker.source.clone(), host.into())
    }

    fn decide(&self, asker: &ScriptAsker, host: &str, answer: Answer) -> Result<bool, ApiError> {
        let permit = self.permit(asker, host);
        let is_allowed = matches!(answer, Answer::Once | Answer::Always);
        {
            let mut said = lock(&self.replies.cookies.said);
            let kept = if is_allowed {
                &mut said.allowed
            } else {
                &mut said.denied
            };
            kept.insert(permit);
        }
        if answer == Answer::Always {
            let mut scripts = self.scripts.clone();
            scripts.push(asker.source.to_string());
            let space = &self.ctx.space()?.id;
            let Owner { id, name, .. } = &self.owner;
            let db = self.ctx.db();
            db.grant_cookies(space, id, name, host, &scripts)?;
            self.ctx.emit(AppEvent::CookiesChanged);
        }
        Ok(is_allowed)
    }
}

#[async_trait]
impl CookieGate for RunCookieGate {
    fn allows(&self, asker: &ScriptAsker, host: &str) -> bool {
        let permit = self.permit(asker, host);
        if lock(&self.replies.cookies.said).allowed.contains(&permit) {
            return true;
        }
        let Ok(space) = self.ctx.space() else {
            return false;
        };
        let db = self.ctx.db();
        // Không đọc được thì coi như chưa cho phép, và câu hỏi sẽ hiện ra.
        db.allows_cookies(&space.id, &self.owner.id, host, &asker.source)
            .unwrap_or(false)
    }

    async fn ask(&self, asker: &ScriptAsker, host: &str) -> bool {
        let _turn = self.replies.cookies.asking.lock().await;
        if self.allows(asker, host) {
            return true;
        }
        if lock(&self.replies.cookies.said)
            .denied
            .contains(&self.permit(asker, host))
        {
            return false;
        }
        let Ok(space) = self.ctx.space() else {
            return false;
        };
        let db = self.ctx.db();
        let changed = db
            .has_cookie_grant(&space.id, &self.owner.id)
            .and_then(|has| {
                let known = db.allows_cookie_script(&space.id, &self.owner.id, &asker.source)?;
                Ok(has && !known)
            })
            .unwrap_or(false);
        let about = AskAbout::Cookies {
            owner: self.owner.name.clone(),
            single: self.owner.single,
            place: asker.owner.clone(),
            source: asker.source.to_string(),
            phase: asker.phase.into(),
            request: asker.item.name.clone(),
            host: host.into(),
            changed,
        };
        let answer = ask(&self.ctx.app, Some(space.id.clone()), &self.replies, about).await;
        // Không ghi được quyền thì không cho đọc, để lần sau còn hỏi lại.
        self.decide(asker, host, answer).unwrap_or(false)
    }
}

impl fmt::Debug for RunCookieGate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RunCookieGate").finish_non_exhaustive()
    }
}

/// Người dùng vừa sửa script ngay trong app thì bản mới được như bản cũ, giống quyền dùng két.
pub(crate) fn follow_edit(
    ctx: &Ctx,
    owner: &str,
    old: Option<&Scripts>,
    new: &Scripts,
) -> Result<(), ApiError> {
    let space = &ctx.space()?.id;
    let db = ctx.db();
    let edited = edited_scripts(old, new);
    if edited.is_empty() || !db.has_cookie_grant(space, owner)? {
        return Ok(());
    }
    for (old, new) in edited {
        let trusted = match old {
            Some(old) => db.allows_cookie_script(space, owner, old)?,
            None => true,
        };
        if trusted {
            db.learn_cookie_script(space, owner, new)?;
        }
    }
    Ok(())
}

//! A script reading cookies of a host other than the request's asks the user, as when it wants the
//! vault.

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

/// A host whose cookies one place's scripts may read without asking.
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
    /// All scripts of this place, so "always allow" allows exactly what exists.
    scripts: Vec<String>,
    replies: Replies,
}

/// What the user answered about cookies in this send or run, kept in [`Replies`].
#[derive(Clone, Default)]
pub(crate) struct CookieReplies {
    said: Arc<Mutex<Said>>,
    /// Held while asking, so several places needing it show one question.
    asking: Arc<tokio::sync::Mutex<()>>,
}

#[derive(Default)]
struct Said {
    allowed: BTreeSet<Permit>,
    denied: BTreeSet<Permit>,
}

/// Which place, script and host.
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
        // Unreadable counts as not allowed, and the question appears.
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
                let known = db.knows_cookie_script(&space.id, &self.owner.id, &asker.source)?;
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
        let answer = ask(&self.ctx, &self.replies, about).await;
        // If the permission cannot be saved, deny, so it is asked again.
        self.decide(asker, host, answer).unwrap_or(false)
    }
}

impl fmt::Debug for RunCookieGate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RunCookieGate").finish_non_exhaustive()
    }
}

/// A script the user just edited in the app keeps the old one's permission, as with the vault.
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
        db.learn_cookie_script(space, owner, old.map(String::as_str), new)?;
    }
    Ok(())
}

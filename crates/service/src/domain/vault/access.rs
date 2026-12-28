//! Két trong tay engine: một bản cho mỗi lần chạy.

use std::{collections::BTreeSet, fmt, sync::Arc};

use async_trait::async_trait;
use s1post_local::{DbError, Key, VaultItem, vault_name};
use s1post_model::{Collection, Event, Node};
use s1post_runner::{MASK, ScriptAsker, Vault, VaultSecret};
use s1post_script::VaultCall;
use tokio::sync::Mutex;

use super::{LOCKED, VaultScripts, grants::Owner, items::check_name, usage::in_script};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        asks::{Answer, AskAbout, Replies, VaultAction, ask},
        keystore::{Outside, fetch, peek, warm},
        monitor::{OfMonitor, vault},
    },
};

pub(crate) struct RunVault {
    ctx: Ctx,
    owner: Owner,
    /// Mọi script của nơi này, để "luôn cho phép" là cho phép đúng những gì đang có.
    scripts: Vec<String>,
    replies: Replies,
}

/// Những gì người dùng đã trả lời về két, nằm trong [`Replies`].
#[derive(Clone, Default)]
pub(crate) struct VaultReplies {
    said: Arc<Mutex<Said>>,
    /// Chuyện về kho ngoài.
    pub outside: Arc<Outside>,
}

#[derive(Default)]
struct Said {
    /// Người dùng không chịu mở khóa.
    stays_locked: bool,
    allowed: BTreeSet<Permit>,
    denied: BTreeSet<Permit>,
}

/// Nơi nào, script nào, làm gì, với mục nào. Hai collection có cùng một đoạn script vẫn phải hỏi riêng.
type Permit = (String, Arc<str>, VaultAction, String);

/// Lỗi tới tay engine là câu cho người dùng đọc.
fn said(error: impl Into<ApiError>) -> String {
    error.into().message
}

impl RunVault {
    pub fn new(ctx: &Ctx, owner: Owner, collection: &Collection) -> Self {
        Self {
            ctx: ctx.clone(),
            owner,
            scripts: scripts_in(collection),
            replies: Replies::default(),
        }
    }

    pub fn sharing(self, replies: Replies) -> Self {
        Self { replies, ..self }
    }

    async fn ask(&self, about: AskAbout) -> Answer {
        ask(&self.ctx, &self.replies, about).await
    }

    /// Lượt chạy không có người ngồi đó.
    fn alone(&self) -> Option<&OfMonitor> {
        self.ctx.monitor.as_deref().filter(|of| of.alone)
    }

    /// Khóa két nếu không phải hỏi ai. Lượt chạy một mình không giữ két mở mãi.
    async fn open_key(&self) -> Result<Option<Key>, ApiError> {
        match self.alone() {
            Some(_) => self.ctx.app.vault_key_unused().await,
            None => self.ctx.app.vault_key().await,
        }
    }

    async fn key(&self, name: &str) -> Result<Key, String> {
        // Giữ suốt lúc hỏi, để nhiều nơi cùng cần thì chỉ hiện một câu.
        let mut before = self.replies.vault.said.lock().await;
        loop {
            if let Some(key) = self.open_key().await.map_err(said)? {
                return Ok(key);
            }
            let about = AskAbout::Unlock { name: name.into() };
            if before.stays_locked || self.ask(about).await == Answer::Deny {
                before.stays_locked = true;
                return Err(format!(
                    "{LOCKED}, so \"{name}\" is not available. Unlock the vault and send again"
                ));
            }
        }
    }

    async fn permit(
        &self,
        asker: &ScriptAsker,
        action: VaultAction,
        name: &str,
    ) -> Result<(), String> {
        if self.ctx.app.settings().vault.scripts == VaultScripts::Never {
            return Err(
                "scripts cannot use the vault because it is turned off for them in Settings > Vault".into(),
            );
        }
        let space = &self.ctx.space().map_err(said)?.id;
        let owner = &self.owner;
        let db = self.ctx.db();
        let permit = |name: &str| {
            let place = owner.id.clone();
            (place, asker.source.clone(), action, name.to_owned())
        };
        let mut before = self.replies.vault.said.lock().await;
        let known = |before: &Said| before.allowed.contains(&permit(name));
        if known(&before)
            || db
                .allows_vault_script(space, &owner.id, &asker.source)
                .map_err(said)?
        {
            return Ok(());
        }
        let refused = || {
            Err(format!(
                "the script of \"{}\" is not allowed to use \"{name}\" from the vault",
                asker.owner
            ))
        };
        if before.denied.contains(&permit(name)) {
            return refused();
        }
        let mut names = vec![name.to_owned()];
        if action == VaultAction::Read {
            names.extend(
                in_script(&asker.source)
                    .into_iter()
                    .map(|name| vault_name(&name)),
            );
            let mut seen = BTreeSet::new();
            names.retain(|name| seen.insert(name.clone()));
        }
        let about = AskAbout::Script {
            owner: owner.name.clone(),
            single: owner.single,
            place: asker.owner.clone(),
            source: asker.source.to_string(),
            phase: asker.phase.into(),
            request: asker.item.name.clone(),
            action,
            names: names.clone(),
            changed: db.has_vault_grant(space, &owner.id).map_err(said)?,
        };
        match self.ask(about).await {
            Answer::Deny | Answer::Filled(_) => {
                before.denied.extend(names.iter().map(|name| permit(name)));
                return refused();
            }
            Answer::Once => {}
            Answer::Always => {
                let mut scripts = self.scripts.clone();
                scripts.push(asker.source.to_string());
                db.grant_vault(space, &owner.id, &owner.name, &scripts)
                    .map_err(said)?;
                self.ctx.app.vault_changed();
            }
        }
        before.allowed.extend(names.iter().map(|name| permit(name)));
        Ok(())
    }

    async fn read(&self, key: &Key, item: &VaultItem) -> Result<Option<VaultSecret>, String> {
        let secret = match &item.link {
            Some(link) => Some(fetch(&self.ctx, key, item, link, Some(&self.replies)).await?),
            None => open(&self.ctx, key, item)?,
        };
        if secret.is_some() {
            self.ctx.db().touch_vault_item(&item.id).map_err(said)?;
        }
        Ok(secret)
    }

    /// Bản chép cho monitor này, khi người dùng đã cho và giá trị chưa đổi từ lúc chép. Máy được
    /// nhận giá trị thì luôn theo mục gốc.
    fn copy(&self, monitor: &str, item: &VaultItem) -> Result<Option<VaultSecret>, String> {
        let space = &self.ctx.space().map_err(said)?.id;
        let value = vault::copied(&self.ctx, space, monitor, item).map_err(said)?;
        value
            .map(|value| VaultSecret::new(&item.name, value, &item.domains))
            .transpose()
    }

    /// Trả về mục vừa đặt, để giá trị đó cũng chỉ tới được những máy mục cho phép.
    fn write(&self, key: &Key, name: &str, value: String) -> Result<VaultSecret, String> {
        let put = self.ctx.db().put_vault_value(key, name, &value);
        let domains = put.map_err(said)?;
        self.ctx.app.vault_changed();
        VaultSecret::new(name, value, &domains)
    }
}

#[async_trait]
impl Vault for RunVault {
    async fn secret(&self, name: &str) -> Result<Option<VaultSecret>, String> {
        let Some(item) = usable(&self.ctx, name)? else {
            return Ok(None);
        };
        if let Some(of) = self.alone()
            && self.open_key().await.map_err(said)?.is_none()
            && let Some(copy) = self.copy(&of.id, &item)?
        {
            return Ok(Some(copy));
        }
        let key = self.key(&item.name).await?;
        self.read(&key, &item).await
    }

    async fn warm(&self, names: &[String]) {
        // Két khóa thì để lượt lấy từng mục hỏi.
        let Ok(Some(key)) = self.open_key().await else {
            return;
        };
        let linked = names
            .iter()
            .filter_map(|name| usable(&self.ctx, name).ok().flatten())
            .filter(|item| item.link.is_some())
            .collect();
        warm(&self.ctx, &key, linked, &self.replies).await;
    }

    async fn script(
        &self,
        asker: &ScriptAsker,
        call: VaultCall,
    ) -> Result<Option<VaultSecret>, String> {
        let (action, name) = match &call {
            VaultCall::Get { key } => (VaultAction::Read, key),
            VaultCall::Set { key, .. } => (VaultAction::Write, key),
            VaultCall::Unset { key } => (VaultAction::Remove, key),
        };
        let name = vault_name(name);
        self.permit(asker, action, &name).await?;
        match call {
            VaultCall::Get { .. } => self.secret(&name).await,
            VaultCall::Set { value, .. } => {
                check_name(&name).map_err(said)?;
                let key = self.key(&name).await?;
                self.write(&key, &name, value).map(Some)
            }
            VaultCall::Unset { .. } => {
                self.key(&name).await?;
                if let Some(item) = self.ctx.db().vault_item(&name).map_err(said)? {
                    if item.link.is_some() {
                        return Err(said(DbError::Linked(item.name)));
                    }
                    self.ctx.db().remove_vault_items(&[item.id]).map_err(said)?;
                    self.ctx.app.vault_changed();
                }
                Ok(None)
            }
        }
    }
}

impl fmt::Debug for RunVault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RunVault").finish_non_exhaustive()
    }
}

/// Để xem trước: không hỏi ai và không gửi đi đâu, nên két khóa thì để dấu che thay cho giá trị.
pub(crate) struct QuietVault(pub Ctx);

#[async_trait]
impl Vault for QuietVault {
    async fn secret(&self, name: &str) -> Result<Option<VaultSecret>, String> {
        let Some(item) = usable(&self.0, name)? else {
            return Ok(None);
        };
        let masked = |name: String| VaultSecret {
            name,
            value: MASK.into(),
            hosts: vec![],
        };
        let Some(key) = self.0.app.vault_key().await.map_err(said)? else {
            return Ok(Some(masked(item.name)));
        };
        let Some(link) = &item.link else {
            return open(&self.0, &key, &item);
        };
        // Xem trước không gọi mạng, chỉ dùng giá trị đang giữ.
        match peek(&self.0, &key, &item, link) {
            Some(value) => VaultSecret::new(&item.name, value, &item.domains).map(Some),
            None => Ok(Some(masked(item.name))),
        }
    }

    async fn script(&self, _: &ScriptAsker, _: VaultCall) -> Result<Option<VaultSecret>, String> {
        Err("scripts cannot use the vault during a preview".into())
    }
}

impl fmt::Debug for QuietVault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QuietVault").finish_non_exhaustive()
    }
}

/// Mục tắt hoặc chưa có giá trị thì coi như không có.
fn usable(ctx: &Ctx, name: &str) -> Result<Option<VaultItem>, String> {
    let item = ctx.db().vault_item(&vault_name(name)).map_err(said)?;
    Ok(item.filter(|item| item.enabled && item.has_value))
}

fn open(ctx: &Ctx, key: &Key, item: &VaultItem) -> Result<Option<VaultSecret>, String> {
    let value = ctx.db().vault_value(key, &item.id).map_err(said)?;
    value
        .map(|value| VaultSecret::new(&item.name, value, &item.domains))
        .transpose()
}

/// Mọi script có nội dung của collection.
pub(crate) fn scripts_in(collection: &Collection) -> Vec<String> {
    fn add(events: &[Event], found: &mut Vec<String>) {
        let written = events
            .iter()
            .filter(|event| !event.source.trim().is_empty());
        found.extend(written.map(|event| event.source.clone()));
    }
    let mut found = vec![];
    add(&collection.events, &mut found);
    let mut waiting: Vec<&Node> = collection.nodes.iter().collect();
    while let Some(node) = waiting.pop() {
        match node {
            Node::Folder(folder) => {
                add(&folder.events, &mut found);
                waiting.extend(&folder.nodes);
            }
            Node::Item(item) => add(&item.events, &mut found),
        }
    }
    found
}

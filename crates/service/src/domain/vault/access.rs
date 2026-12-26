//! Két trong tay engine: một bản cho mỗi lần chạy.

use std::{collections::BTreeSet, fmt, sync::Arc};

use async_trait::async_trait;
use s1post_local::{Key, NewVaultItem, VaultItem};
use s1post_model::{Collection, Event, Node};
use s1post_runner::{HostRule, MASK, Vault, VaultAsker, VaultSecret};
use s1post_script::VaultCall;
use tokio::sync::Mutex;

use super::{
    LOCKED, VaultScripts,
    asks::{Answer, VaultAction, VaultAskAbout, ask},
    grants::Owner,
    items::name_of,
    usage::in_script,
};
use crate::{ApiError, ctx::Ctx, domain::request::owner::Owners};

/// Nhớ những gì người dùng đã trả lời trong lần chạy này.
pub(crate) struct RunVault {
    ctx: Ctx,
    owner: Owner,
    owners: Owners,
    /// Mọi script của nơi này, để "luôn cho phép" là cho phép đúng những gì đang có.
    scripts: Vec<String>,
    said: Mutex<Said>,
}

#[derive(Default)]
struct Said {
    /// Người dùng không chịu mở khóa.
    stays_locked: bool,
    allowed: BTreeSet<Permit>,
    denied: BTreeSet<Permit>,
}

/// Script nào, làm gì, với mục nào.
type Permit = (Arc<str>, VaultAction, String);

/// Lỗi tới tay engine là câu cho người dùng đọc.
fn said(error: impl Into<ApiError>) -> String {
    error.into().message
}

impl RunVault {
    pub fn new(ctx: &Ctx, owner: Owner, owners: Owners, collection: &Collection) -> Self {
        Self {
            ctx: ctx.clone(),
            owner,
            owners,
            scripts: scripts_in(collection),
            said: Mutex::default(),
        }
    }

    fn space(&self) -> Option<String> {
        self.ctx.space.as_ref().map(|space| space.id.clone())
    }

    async fn key(&self, name: &str) -> Result<Key, String> {
        // Giữ suốt lúc hỏi, để nhiều nơi cùng cần thì chỉ hiện một câu.
        let mut before = self.said.lock().await;
        loop {
            if let Some(key) = self.ctx.app.vault_key().await.map_err(said)? {
                return Ok(key);
            }
            let about = VaultAskAbout::Unlock { name: name.into() };
            if before.stays_locked || ask(&self.ctx.app, self.space(), about).await == Answer::Deny
            {
                before.stays_locked = true;
                return Err(format!(
                    "{LOCKED} nên chưa lấy được \"{name}\". Mở khóa két rồi gửi lại"
                ));
            }
        }
    }

    async fn permit(
        &self,
        asker: &VaultAsker,
        action: VaultAction,
        name: &str,
    ) -> Result<(), String> {
        if self.ctx.app.settings().vault.scripts == VaultScripts::Never {
            return Err(
                "script không được dùng két, vì mục này đang tắt trong Cài đặt > Két bí mật".into(),
            );
        }
        let space = &self.ctx.space().map_err(said)?.id;
        let owner = &self.owner;
        let db = self.ctx.db();
        let permit = |name: &str| (asker.source.clone(), action, name.to_owned());
        let mut before = self.said.lock().await;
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
                "script của \"{}\" không được phép dùng \"{name}\" trong két",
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
                    .map(|name| name_of(&name)),
            );
            let mut seen = BTreeSet::new();
            names.retain(|name| seen.insert(name.clone()));
        }
        let about = VaultAskAbout::Script {
            owner: owner.name.clone(),
            single: owner.single,
            place: asker.owner.clone(),
            place_id: self.owners.id(&asker.owner),
            phase: asker.phase.into(),
            request: asker.item.name.clone(),
            action,
            names: names.clone(),
            changed: db.has_vault_grant(space, &owner.id).map_err(said)?,
        };
        match ask(&self.ctx.app, self.space(), about).await {
            Answer::Deny => {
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

    fn read(&self, key: &Key, item: &VaultItem) -> Result<Option<VaultSecret>, String> {
        let secret = open(&self.ctx, key, item)?;
        if secret.is_some() {
            self.ctx.db().touch_vault_item(&item.id).map_err(said)?;
        }
        Ok(secret)
    }

    /// Trả về mục vừa đặt, để giá trị đó cũng chỉ tới được những máy mục cho phép.
    fn write(&self, key: &Key, name: &str, value: String) -> Result<VaultSecret, String> {
        let db = self.ctx.db();
        let hosts = match db.vault_item(name).map_err(said)? {
            Some(item) => {
                let hosts = hosts(&item)?;
                db.set_vault_value(key, &item.id, Some(&value))
                    .map_err(said)?;
                hosts
            }
            None => {
                let new = NewVaultItem {
                    name: name.to_owned(),
                    value: Some(value.clone()),
                    enabled: true,
                    ..NewVaultItem::default()
                };
                db.add_vault_item(key, &new).map_err(said)?;
                vec![]
            }
        };
        self.ctx.app.vault_changed();
        Ok(VaultSecret {
            name: name.to_owned(),
            value,
            hosts,
        })
    }
}

#[async_trait]
impl Vault for RunVault {
    async fn secret(&self, name: &str) -> Result<Option<VaultSecret>, String> {
        let Some(item) = usable(&self.ctx, name)? else {
            return Ok(None);
        };
        let key = self.key(&item.name).await?;
        self.read(&key, &item)
    }

    async fn script(
        &self,
        asker: &VaultAsker,
        call: VaultCall,
    ) -> Result<Option<VaultSecret>, String> {
        let (action, name) = match &call {
            VaultCall::Get { key } => (VaultAction::Read, key),
            VaultCall::Set { key, .. } => (VaultAction::Write, key),
            VaultCall::Unset { key } => (VaultAction::Remove, key),
        };
        let name = name_of(name);
        self.permit(asker, action, &name).await?;
        match call {
            VaultCall::Get { .. } => self.secret(&name).await,
            VaultCall::Set { value, .. } => {
                super::items::check_name(&name).map_err(said)?;
                let key = self.key(&name).await?;
                self.write(&key, &name, value).map(Some)
            }
            VaultCall::Unset { .. } => {
                self.key(&name).await?;
                if let Some(item) = self.ctx.db().vault_item(&name).map_err(said)? {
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
        match self.0.app.vault_key().await.map_err(said)? {
            Some(key) => open(&self.0, &key, &item),
            None => Ok(Some(VaultSecret {
                name: item.name,
                value: MASK.into(),
                hosts: vec![],
            })),
        }
    }

    async fn script(&self, _: &VaultAsker, _: VaultCall) -> Result<Option<VaultSecret>, String> {
        Err("đang xem trước nên script không dùng được két".into())
    }
}

impl fmt::Debug for QuietVault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QuietVault").finish_non_exhaustive()
    }
}

/// Mục tắt hoặc chưa có giá trị thì coi như không có.
fn usable(ctx: &Ctx, name: &str) -> Result<Option<VaultItem>, String> {
    let item = ctx.db().vault_item(&name_of(name)).map_err(said)?;
    Ok(item.filter(|item| item.enabled && item.has_value))
}

fn open(ctx: &Ctx, key: &Key, item: &VaultItem) -> Result<Option<VaultSecret>, String> {
    let hosts = hosts(item)?;
    let value = ctx.db().vault_value(key, &item.id).map_err(said)?;
    Ok(value.map(|value| VaultSecret {
        name: item.name.clone(),
        value,
        hosts,
    }))
}

/// Bỏ qua một dòng không đọc được có thể làm danh sách thành trống, tức là gửi tới đâu cũng được.
fn hosts(item: &VaultItem) -> Result<Vec<HostRule>, String> {
    let rules = item.domains.iter().map(|domain| HostRule::parse(domain));
    rules
        .collect::<Result<_, _>>()
        .map_err(|error| format!("\"{}\" trong két: {error}", item.name))
}

fn scripts_in(collection: &Collection) -> Vec<String> {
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

//! Két bí mật của máy, dùng chung với app.

use std::{env, fs, path::PathBuf, sync::Arc};

use anyhow::{Context, Result, anyhow, bail};
use async_trait::async_trait;
use s1post_local::{DATABASE, Db, FileKey, Key, VaultItem, check_vault_name, vault_name};
use s1post_runner::{ScriptAsker, Vault, VaultSecret};
use s1post_script::VaultCall;
use tokio::sync::Mutex;

use crate::{
    ask::{Answer, hidden},
    problem,
};

/// App đọc cùng biến này.
const DATA: &str = "S1POST_DATA";
/// Bằng `identifier` trong `tauri.conf.json`, vì đó là tên thư mục dữ liệu của app.
const APP: &str = "dev.s1post.desktop";
pub const PASSWORD: &str = "S1POST_VAULT_PASSWORD";
const TRIES: usize = 3;

pub(crate) fn data_dir() -> Result<PathBuf> {
    if let Some(dir) = env::var_os(DATA).filter(|dir| !dir.is_empty()) {
        return Ok(dir.into());
    }
    let home = || env::home_dir().context("không tìm thấy thư mục nhà để mở két");
    let given = |name: &str| env::var_os(name).map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support")
    } else if cfg!(windows) {
        given("APPDATA").context("không tìm thấy thư mục dữ liệu của app để mở két")?
    } else {
        match given("XDG_DATA_HOME").filter(|dir| dir.is_absolute()) {
            Some(dir) => dir,
            None => home()?.join(".local/share"),
        }
    };
    let dir = base.join(APP);
    // Bản đang phát triển không được đụng vào dữ liệu thật.
    Ok(if cfg!(debug_assertions) {
        dir.join("dev")
    } else {
        dir
    })
}

/// `None` khi máy này chưa có két nào.
pub fn open() -> Result<Option<Db>> {
    let dir = data_dir()?;
    if !dir.join(DATABASE).exists() {
        return Ok(None);
    }
    open_in(&dir).map(Some)
}

pub fn open_or_create() -> Result<Db> {
    let dir = data_dir()?;
    fs::create_dir_all(&dir).with_context(|| format!("không tạo được {}", dir.display()))?;
    open_in(&dir)
}

fn open_in(dir: &std::path::Path) -> Result<Db> {
    Db::open_beside(&dir.join(DATABASE), Arc::new(FileKey(dir.join("key"))))
        .with_context(|| format!("không mở được két trong {}", dir.display()))
}

/// Khóa két. Có đặt mật khẩu thì lấy từ biến môi trường, không thì hỏi ở terminal.
pub async fn unlock(db: &Arc<Db>) -> Result<Key> {
    if let Some(key) = db.vault_key()? {
        return Ok(key);
    }
    if let Some(password) = env::var(PASSWORD).ok().filter(|text| !text.is_empty()) {
        return check(db, password)
            .await?
            .ok_or_else(|| anyhow!("mật khẩu trong {PASSWORD} không mở được két"));
    }
    let mut prompt = "Mật khẩu của két: ";
    for _ in 0..TRIES {
        match hidden(prompt).await {
            Answer::Typed(password) => {
                if let Some(key) = check(db, password).await? {
                    return Ok(key);
                }
            }
            Answer::Cancelled => bail!("két vẫn khóa vì chưa có mật khẩu"),
            Answer::Nobody => {
                bail!("két đang khóa. Đặt mật khẩu của két vào biến môi trường {PASSWORD}")
            }
        }
        prompt = "Mật khẩu chưa đúng. Gõ lại: ";
    }
    bail!("két vẫn khóa vì mật khẩu sai {TRIES} lần")
}

/// `None` khi mật khẩu sai. Tính khóa từ mật khẩu mất gần một giây nên phải ra luồng khác.
async fn check(db: &Arc<Db>, password: String) -> Result<Option<Key>> {
    let db = db.clone();
    let opened = tokio::task::spawn_blocking(move || db.unlock_vault(&password));
    Ok(opened.await??)
}

/// Két cho `run` và `send`. Chỉ mở, và chỉ hỏi mật khẩu, khi có request thật sự cần.
#[derive(Default)]
pub struct MachineVault {
    allows_scripts: bool,
    opened: Mutex<Opened>,
}

#[derive(Default)]
struct Opened {
    db: Option<Arc<Db>>,
    key: Option<Key>,
    /// Vì sao không mở được. Có rồi thì không hỏi lại ở từng request.
    refused: Option<String>,
}

fn said(error: impl Into<anyhow::Error>) -> String {
    problem::explain(&error.into())
}

impl MachineVault {
    pub fn new(allows_scripts: bool) -> Self {
        Self {
            allows_scripts,
            ..Self::default()
        }
    }

    async fn key(&self, db: &Arc<Db>, name: &str) -> Result<Key, String> {
        // Giữ suốt lúc hỏi, để nhiều nơi cùng cần thì chỉ hỏi một lần.
        let mut opened = self.opened.lock().await;
        if let Some(key) = &opened.key {
            return Ok(key.clone());
        }
        if opened.refused.is_none() {
            match unlock(db).await {
                Ok(key) => {
                    opened.key = Some(key.clone());
                    return Ok(key);
                }
                Err(error) => opened.refused = Some(said(error)),
            }
        }
        let why = opened.refused.as_deref().unwrap_or_default();
        Err(format!("chưa lấy được \"{name}\": {why}"))
    }

    /// `None` khi máy này chưa có két, trừ khi `creates`.
    async fn db(&self, creates: bool) -> Result<Option<Arc<Db>>, String> {
        let mut opened = self.opened.lock().await;
        if opened.db.is_none() {
            let db = if creates {
                open_or_create().map(Some)
            } else {
                open()
            };
            opened.db = db.map_err(said)?.map(Arc::new);
        }
        Ok(opened.db.clone())
    }

    async fn read(&self, db: &Arc<Db>, item: &VaultItem) -> Result<Option<VaultSecret>, String> {
        let key = self.key(db, &item.name).await?;
        let Some(value) = db.vault_value(&key, &item.id).map_err(said)? else {
            return Ok(None);
        };
        db.touch_vault_item(&item.id).map_err(said)?;
        VaultSecret::new(&item.name, value, &item.domains).map(Some)
    }
}

#[async_trait]
impl Vault for MachineVault {
    async fn secret(&self, name: &str) -> Result<Option<VaultSecret>, String> {
        let Some(db) = self.db(false).await? else {
            return Ok(None);
        };
        let item = db.vault_item(&vault_name(name)).map_err(said)?;
        match item.filter(|item| item.enabled && item.has_value) {
            Some(item) => self.read(&db, &item).await,
            None => Ok(None),
        }
    }

    async fn script(
        &self,
        _: &ScriptAsker,
        call: VaultCall,
    ) -> Result<Option<VaultSecret>, String> {
        if !self.allows_scripts {
            return Err(
                "script không được dùng két khi chạy bằng dòng lệnh. Thêm --allow-vault-scripts nếu bạn tin mọi script trong đó".into(),
            );
        }
        match call {
            VaultCall::Get { key } => self.secret(&key).await,
            VaultCall::Set { key: name, value } => {
                let name = vault_name(&name);
                check_vault_name(&name)?;
                let Some(db) = self.db(true).await? else {
                    return Ok(None);
                };
                let key = self.key(&db, &name).await?;
                let domains = db.put_vault_value(&key, &name, &value).map_err(said)?;
                VaultSecret::new(&name, value, &domains).map(Some)
            }
            VaultCall::Unset { key: name } => {
                let name = vault_name(&name);
                if let Some(db) = self.db(false).await?
                    && let Some(item) = db.vault_item(&name).map_err(said)?
                {
                    self.key(&db, &name).await?;
                    db.remove_vault_items(&[item.id]).map_err(said)?;
                }
                Ok(None)
            }
        }
    }
}

impl std::fmt::Debug for MachineVault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MachineVault").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_and_the_app_share_one_folder() {
        let config = include_str!("../../../app/src-tauri/tauri.conf.json");
        let config: serde_json::Value = serde_json::from_str(config).unwrap();
        assert_eq!(config["identifier"], APP);
    }
}

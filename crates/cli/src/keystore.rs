//! Kho bí mật ngoài khi chạy bằng dòng lệnh: cùng két, cùng kết nối, cùng phiên đăng nhập với app.

use std::{env, path::PathBuf, sync::Arc, time::Duration};

use s1post_http::{Client, ClientConfig, ProxyConfig};
use s1post_keystore::{
    Credentials, Environment, Keeper, Place, Session, Sessions, Settings, Step, Store, Trouble,
    TroubleKind,
};
use s1post_local::{Db, Key, StoreSecret, VaultItem, VaultLink, VaultStore};

use crate::ask::{Answer, hidden};

/// Một lần chạy dùng lại giá trị đã lấy.
pub const KEPT_FOR: Duration = Duration::from_secs(60 * 60);

/// Cho `secret link` và `secret check`, không có cờ mạng nào: proxy lấy từ biến môi trường như `run`.
pub fn usual_network() -> ClientConfig {
    ClientConfig {
        proxy: ProxyConfig {
            from_environment: true,
            ..ProxyConfig::default()
        },
        ..ClientConfig::default()
    }
}

pub fn keeper(client: ClientConfig) -> Result<Keeper, String> {
    let client = Client::new(client).map_err(|error| error.to_string())?;
    let home = env::home_dir();
    let path = env::var_os("PATH").unwrap_or_default();
    let path: Vec<PathBuf> = env::split_paths(&path).collect();
    Ok(Keeper::new(Environment {
        client,
        aws: home.as_ref().map(|home| home.join(".aws")),
        home,
        search_path: Arc::new(move |_| path.clone()),
        processes: true,
    }))
}

/// Phiên đăng nhập cất trong két, nên lần chạy sau và app đều dùng được.
pub struct Desk {
    pub db: Arc<Db>,
    pub key: Key,
}

impl Sessions for Desk {
    fn load(&self, store: &str) -> Option<Session> {
        let text = self.db.store_secret(&self.key, store, StoreSecret::Session);
        serde_json::from_str(&text.ok()??).ok()
    }

    fn save(&self, store: &str, session: Option<&Session>) {
        let text = session.and_then(|session| serde_json::to_string(session).ok());
        // Cất không được thì lần sau đăng nhập lại.
        let _ = self
            .db
            .set_store_secret(&self.key, store, StoreSecret::Session, text.as_deref());
    }
}

pub fn settings(row: &VaultStore) -> Result<Settings, String> {
    serde_json::from_str(&row.config).map_err(|_| {
        format!(
            "kho \"{}\" có cấu hình mà bản s1post này không đọc được",
            row.name
        )
    })
}

pub fn store(db: &Db, key: &Key, row: &VaultStore) -> Result<Store, String> {
    let Settings { remember, config } = settings(row)?;
    let sealed = db
        .store_secret(key, &row.id, StoreSecret::Credentials)
        .map_err(|error| error.to_string())?;
    let credentials = match sealed {
        Some(text) => serde_json::from_str(&text).map_err(|error| error.to_string())?,
        None => Credentials::default(),
    };
    Ok(Store {
        id: row.id.clone(),
        name: row.name.clone(),
        config,
        credentials,
        remember,
    })
}

/// Giá trị của một mục liên kết. Dòng lệnh không mở trình duyệt, riêng mã MFA thì hỏi ở terminal.
pub async fn fetch(
    keeper: &Keeper,
    desk: &Desk,
    item: &VaultItem,
    link: &VaultLink,
) -> Result<String, String> {
    let rows = desk.db.vault_stores().map_err(|error| error.to_string())?;
    let row = rows
        .iter()
        .find(|row| row.id == link.store)
        .ok_or_else(|| {
            format!(
                "mục \"{}\" lấy từ một kho đã bị xóa. Mở app rồi sửa mục sang kho khác",
                item.name
            )
        })?;
    let store = store(&desk.db, &desk.key, row)?;
    let failed = |trouble: Trouble| match trouble.kind {
        TroubleKind::SignIn | TroubleKind::Code => format!(
            "chưa đăng nhập kho \"{}\" nên chưa lấy được mục \"{}\". Mở app đăng nhập một lần rồi chạy \
             lại",
            store.name, item.name
        ),
        _ => format!(
            "chưa lấy được giá trị từ kho \"{}\" cho mục \"{}\": {}",
            store.name, item.name, trouble.message
        ),
    };
    let place =
        Place::read(store.config.kind(), &link.place).map_err(|why| failed(Trouble::other(why)))?;
    match keeper.read(&store, &place, KEPT_FOR, desk).await {
        Ok(found) => Ok(found.value),
        Err(trouble)
            if trouble.kind == TroubleKind::Code && keeper.step(&store) == Some(Step::Code) =>
        {
            let prompt = format!("Mã MFA cho kho \"{}\": ", store.name);
            let Answer::Typed(code) = hidden(&prompt).await else {
                return Err(failed(trouble));
            };
            keeper.enter(&store, &code, desk).await.map_err(failed)?;
            let found = keeper.read(&store, &place, KEPT_FOR, desk).await;
            found.map(|found| found.value).map_err(failed)
        }
        Err(trouble) => Err(failed(trouble)),
    }
}

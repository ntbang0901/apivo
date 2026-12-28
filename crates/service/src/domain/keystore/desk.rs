//! Đọc kết nối từ cơ sở dữ liệu, cất phiên đăng nhập, và ghi các lượt gọi ra console.

use std::sync::Arc;

use s1post_keystore::{Call, Credentials, Session, Sessions, Settings, Store};
use s1post_local::{Key, StoreSecret, VaultStore};

use crate::{
    ApiError, App, AppEvent, ErrorCode,
    ctx::Ctx,
    domain::{console::ConsoleBody, monitor::OfMonitor},
    space::Space,
};

pub(super) fn saved(row: &VaultStore) -> Result<Settings, ApiError> {
    serde_json::from_str(&row.config).map_err(|_| {
        ApiError::refused(format!(
            "store \"{}\" has settings this version of the app cannot read. Update the app",
            row.name
        ))
    })
}

/// Kết nối kèm khóa đăng nhập đã mở.
pub(super) fn store(app: &App, key: &Key, row: &VaultStore) -> Result<Store, ApiError> {
    let Settings { remember, config } = saved(row)?;
    let sealed = app
        .db()
        .store_secret(key, &row.id, StoreSecret::Credentials)?;
    let credentials = match sealed {
        Some(text) => serde_json::from_str(&text)?,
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

/// Kết nối còn đó, hoặc báo đã bị xóa.
pub(super) fn open_store(app: &App, key: &Key, id: &str) -> Result<Store, ApiError> {
    let row = app
        .db()
        .vault_store(id)?
        .ok_or_else(|| ApiError::new(ErrorCode::NotFound, "this store was deleted"))?;
    store(app, key, &row)
}

/// Nơi các lượt gọi của một việc được ghi và phiên được cất. Cầm khóa két nên dựng cho từng lượt.
pub(crate) struct Desk {
    app: App,
    key: Key,
    space: Option<Arc<Space>>,
    monitor: Option<Arc<OfMonitor>>,
    /// Nhóm dòng console: mã của lần gửi hay lần chạy.
    send: String,
    /// Mục trong két đang cần, khi có.
    item: Option<String>,
}

impl Desk {
    pub fn new(ctx: &Ctx, key: Key) -> Self {
        Self {
            app: ctx.app.clone(),
            key,
            space: ctx.space.clone(),
            monitor: ctx.monitor.clone(),
            send: "keystore".into(),
            item: None,
        }
    }

    pub fn grouped(self, send: Option<&str>) -> Self {
        match send {
            Some(send) => Self {
                send: send.to_owned(),
                ..self
            },
            None => self,
        }
    }

    pub fn for_item(self, item: &str) -> Self {
        Self {
            item: Some(item.to_owned()),
            ..self
        }
    }

    fn ctx(&self) -> Ctx {
        Ctx {
            app: self.app.clone(),
            space: self.space.clone(),
            monitor: self.monitor.clone(),
        }
    }
}

impl Sessions for Desk {
    fn load(&self, store: &str) -> Option<Session> {
        let text = self
            .app
            .db()
            .store_secret(&self.key, store, StoreSecret::Session);
        serde_json::from_str(&text.ok()??).ok()
    }

    fn save(&self, store: &str, session: Option<&Session>) {
        let text = session.and_then(|session| serde_json::to_string(session).ok());
        let db = self.app.db();
        // Kết nối vừa bị xóa thì không còn chỗ cất, lần sau đăng nhập lại.
        let _ = db.set_store_secret(&self.key, store, StoreSecret::Session, text.as_deref());
    }

    fn reading(&self, store: &Store, done: bool) {
        self.ctx().emit(AppEvent::ReadingStore {
            send: self.send.clone(),
            store: store.name.clone(),
            done,
        });
    }

    fn called(&self, call: &Call) {
        let ctx = self.ctx();
        let body = ConsoleBody::Keystore {
            store: call.store.clone(),
            item: self.item.clone(),
            what: call.what.clone(),
            status: call.status,
            elapsed: u32::try_from(call.elapsed.as_millis()).unwrap_or(u32::MAX),
            error: call.error.clone(),
        };
        self.app.console().write(&ctx, &self.send, None, body);
    }
}

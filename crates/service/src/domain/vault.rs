//! Két bí mật dùng chung cho mọi workspace trên máy này.
//!
//! Giá trị chỉ rời khỏi đây theo ba đường: người dùng bấm xem hay chép, engine đặt vào request, và script
//! đã được cho phép.

mod access;
mod grants;
mod items;
mod lock;
mod transfer;
mod usage;

use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, App, AppEvent, ctx::Ctx, domain::monitor, route::Route};
pub(crate) use access::{QuietVault, RunVault, VaultReplies, scripts_in};
pub(crate) use grants::{Owner, edited_scripts, follow_edit};
pub(crate) use items::{VaultItemView, check_name, clean_domains};
use lock::Open;
pub(crate) use usage::{builds_names, collect as items_named_in};

/// Câu lỗi khi request cần két mà két vẫn khóa mở đầu bằng chữ này.
pub(crate) const LOCKED: &str = "the vault is locked";

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = lock::routes();
    routes.extend(items::routes());
    routes.extend(grants::routes());
    routes.extend(usage::routes());
    routes.extend(transfer::routes());
    routes.push(Route::new("vault.showInConsole", show_in_console));
    routes
}

/// Phần của két chỉ sống cùng app, không nằm trên đĩa.
#[derive(Default)]
pub(crate) struct Vaults {
    open: Mutex<Option<Open>>,
    /// Người dùng tạm tắt che trong console. Mở lại app thì che như cũ.
    in_console: AtomicBool,
}

impl Vaults {
    pub fn is_shown_in_console(&self) -> bool {
        self.in_console.load(Ordering::Relaxed)
    }
}

impl App {
    pub(in crate::domain) fn vault_changed(&self) {
        // Mọi thay đổi giá trị đều làm lúc két mở, nên đây là chỗ bản chép cho monitor theo kịp. Một
        // bản chép hỏng không được chặn việc đang làm: monitor sẽ tự báo bị chặn.
        if let Some(key) = self.open_vault_key() {
            let _ = monitor::vault::refresh(self, &key);
        }
        self.emit(None, AppEvent::VaultChanged);
    }
}

#[derive(Deserialize, TS)]
struct ShowInConsole {
    on: bool,
}

async fn show_in_console(ctx: Ctx, params: ShowInConsole) -> Result<(), ApiError> {
    ctx.app
        .vault()
        .in_console
        .store(params.on, Ordering::Relaxed);
    ctx.app.vault_changed();
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct VaultSettings {
    /// Số phút không dùng tới thì tự khóa, 0 là không tự khóa. Chỉ có nghĩa khi két có mật khẩu.
    pub lock_after_min: u32,
    pub lock_on_sleep: bool,
    pub scripts: VaultScripts,
    /// Số phút giữ giá trị lấy từ kho ngoài trong bộ nhớ, tối đa 60. 0 là mỗi request lấy lại.
    pub store_cache_min: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum VaultScripts {
    /// Hỏi từng collection.
    Ask,
    Never,
}

impl Default for VaultSettings {
    fn default() -> Self {
        Self {
            lock_after_min: 15,
            lock_on_sleep: true,
            scripts: VaultScripts::Ask,
            store_cache_min: 60,
        }
    }
}

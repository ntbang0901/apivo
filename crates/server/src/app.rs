//! Mọi thứ một server đang chạy giữ: kho, cấu hình, và những con đếm chỉ nằm trong bộ nhớ.

use std::{path::Path, sync::OnceLock};

use crate::{
    account::attempts::Attempts,
    audit::{Denials, Refusal},
    changes::Hub,
    clock::Clock,
    config::Config,
    data::Store,
    door::{Call, error::Trouble, limit::Rates},
    log::Log,
};

const LONGEST_ID: usize = 100;

pub struct App {
    pub config: Config,
    pub store: Store,
    pub clock: Clock,
    pub log: Log,
    pub rates: Rates,
    pub attempts: Attempts,
    pub denials: Denials,
    pub changes: Hub,
    /// Mã riêng của server, không đổi khi đổi địa chỉ.
    pub server_id: String,
    /// Địa chỉ của chính mình, như trình duyệt ghi trong header `Origin`. Đặt khi đã mở cổng.
    pub origin: OnceLock<String>,
}

/// Những thứ test thay được.
pub struct Surroundings {
    pub clock: Clock,
    pub log: Log,
    pub rates: Rates,
}

impl Default for Surroundings {
    fn default() -> Self {
        Self {
            clock: Clock::default(),
            log: Log::stdout(),
            rates: Rates::default(),
        }
    }
}

impl App {
    /// Mở kho đã `setup` và mở đời mới.
    pub async fn open(dir: &Path, config: Config, around: Surroundings) -> Result<Self, Trouble> {
        let changes = Hub::default();
        let store = Store::open(dir, around.clock.clone(), changes.publisher())?;
        let server_id = store
            .readers
            .read(|db| Ok(db.query_row("SELECT server FROM meta", [], |r| r.get(0))?))
            .await?;
        // Trước khi nhận lượt gọi nào, không hỏi vì sao mình khởi động.
        store.new_epoch().await?;
        Ok(Self {
            origin: OnceLock::new(),
            config,
            clock: around.clock,
            log: around.log,
            rates: around.rates,
            attempts: Attempts::default(),
            denials: Denials::default(),
            changes,
            server_id,
            store,
        })
    }

    /// Ghi nhớ một lượt bị từ chối ở cửa, vào nhật ký của team người gọi.
    pub fn denied(&self, call: &Call, account: &str, team: Option<String>) {
        // ID ở đây do người gọi tự viết, dài bao nhiêu cũng được.
        let short = |id: &str| id.chars().take(LONGEST_ID).collect::<String>();
        let place = match (call.spot.workspace.as_str(), call.spot.item.as_str()) {
            ("", "") => String::new(),
            ("", item) => format!("item:{}", short(item)),
            (workspace, _) => format!("workspace:{}", short(workspace)),
        };
        self.denials.note(
            self.clock.now(),
            &Refusal {
                actor: Some(account.into()),
                credential: call.badge.as_ref().map(|badge| badge.id.clone()),
                team,
                ip: Some(call.ip.to_string()),
                act: format!("denied {}", call.route),
                place,
            },
        );
    }
}

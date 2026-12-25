use s1post_local::HistoryEntry;
use serde::Serialize;
use ts_rs::TS;

use crate::domain::console::ConsoleEntry;

/// Tin báo cho mọi cửa sổ khi có gì đổi mà không phải do chính cửa sổ đó vừa làm.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AppEvent {
    /// Phần tử được thêm, sửa hay xóa, kể cả khi file bị sửa từ bên ngoài.
    ItemsChanged {
        added: Vec<String>,
        changed: Vec<String>,
        removed: Vec<String>,
        /// Thứ tự hoặc chỗ đứng trong cây đã đổi.
        moved: bool,
    },
    TrashChanged,
    /// Giá trị riêng của biến trong các scope này đã đổi, thường là do script.
    ValuesChanged {
        scopes: Vec<String>,
    },
    CookiesChanged,
    SettingsChanged,
    HistoryAdded {
        entry: HistoryEntry,
    },
    HistoryChanged,
    Console {
        entries: Vec<ConsoleEntry>,
    },
    /// Có sự kiện bị rơi vì nơi nghe quá chậm. Giao diện phải đọc lại mọi thứ.
    Resync,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Envelope {
    /// `null` là chuyện của cả app.
    pub workspace: Option<String>,
    pub event: AppEvent,
}

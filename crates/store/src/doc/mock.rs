//! Mock: server giả chạy trên máy, trả lời bằng ví dụ đã lưu của một collection.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::compact;

/// Cổng của mock đầu tiên.
pub const MOCK_PORT: u16 = 4500;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    /// ID collection cung cấp ví dụ.
    #[serde(skip_serializing_if = "compact::none")]
    pub collection: Option<String>,
    /// ID môi trường cung cấp giá trị biến cho mẫu trả lời.
    #[serde(skip_serializing_if = "compact::none")]
    pub environment: Option<String>,
    pub port: u16,
    /// Trả các header cho phép trình duyệt gọi từ trang khác.
    #[serde(skip_serializing_if = "compact::on")]
    pub cors: bool,
    #[serde(rename = "match", skip_serializing_if = "compact::is_default")]
    pub matching: MockMatch,
    /// Biến địa chỉ gốc mà app trỏ vào mock này.
    #[serde(skip_serializing_if = "compact::none")]
    pub address: Option<MockAddress>,
    pub scenarios: Vec<MockScenario>,
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

impl Default for MockDoc {
    fn default() -> Self {
        Self {
            name: String::new(),
            description: String::new(),
            collection: None,
            environment: None,
            port: MOCK_PORT,
            cors: true,
            matching: MockMatch::default(),
            address: None,
            scenarios: vec![MockScenario {
                name: "default".into(),
                default: true,
                ..MockScenario::default()
            }],
            extra: Map::new(),
        }
    }
}

impl MockDoc {
    /// Kịch bản chạy khi không chọn gì.
    pub fn default_scenario(&self) -> Option<&MockScenario> {
        let marked = self.scenarios.iter().find(|scenario| scenario.default);
        marked.or(self.scenarios.first())
    }
}

/// Cách chọn ví dụ ngoài method và đường dẫn.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockMatch {
    /// Body của request gửi tới phải bằng body của ví dụ.
    #[serde(skip_serializing_if = "compact::off")]
    pub body: bool,
    /// Tên các header phải bằng header của ví dụ.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub headers: Vec<String>,
    /// Chấp nhận một đoạn đường dẫn gõ sai chút ít.
    #[serde(skip_serializing_if = "compact::off")]
    pub loose: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockAddress {
    /// ID môi trường chứa biến.
    #[serde(deserialize_with = "super::text")]
    pub environment: String,
    #[serde(deserialize_with = "super::text")]
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockScenario {
    /// Chữ thường, số, `-` và `_`, vì tên đi được trong header.
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::off")]
    pub default: bool,
    /// ID request tới ID ví dụ luôn trả về cho request đó.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub pins: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub faults: MockFaults,
}

/// Những điều cố ý làm sai để thử app.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(optional_fields)]
pub struct MockFaults {
    /// Mili giây chờ trước khi trả lời.
    #[serde(skip_serializing_if = "compact::none")]
    pub delay_ms: Option<u32>,
    /// Có thì độ chờ là ngẫu nhiên từ `delay_ms` tới số này.
    #[serde(skip_serializing_if = "compact::none")]
    pub delay_max_ms: Option<u32>,
    /// Quá số lần gọi này trong một phút thì trả 429.
    #[serde(skip_serializing_if = "compact::none")]
    pub per_minute: Option<u32>,
    /// Chừng này lần gọi đầu của mỗi địa chỉ thì lỗi.
    #[serde(skip_serializing_if = "compact::none")]
    pub fail_first: Option<u32>,
    /// Status khi lỗi. Không có `fail_first` thì mọi lần gọi đều trả status này.
    #[serde(skip_serializing_if = "compact::none")]
    pub status: Option<u16>,
    /// Phần trăm lần gọi trả lỗi 5xx ngẫu nhiên.
    #[serde(skip_serializing_if = "compact::none")]
    pub chaos_percent: Option<u8>,
    #[serde(skip_serializing_if = "compact::none")]
    pub end: Option<FaultEnd>,
    /// Chỉ áp cho các địa chỉ này, ví dụ `POST /orders/*`. Trống là mọi địa chỉ.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub only: Vec<String>,
}

/// Cách kết thúc kết nối thay vì trả lời đủ.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum FaultEnd {
    /// Đóng kết nối mà không trả gì.
    Close,
    /// Không bao giờ trả lời.
    Hang,
    /// Gửi nửa body rồi đóng.
    Cut,
}

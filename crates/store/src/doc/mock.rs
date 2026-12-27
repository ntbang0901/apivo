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
    #[serde(skip_serializing_if = "compact::is_default")]
    #[ts(optional, as = "Option<MockAnswers>")]
    pub answers: MockAnswers,
    /// Body lớn hơn mức này thì code không nhận sẵn trong `req.body`, ví dụ `5mb` hay `unlimited`.
    #[serde(skip_serializing_if = "compact::none")]
    #[ts(optional)]
    pub max_body: Option<String>,
    /// Mỗi phiên gọi giữ state riêng.
    #[serde(skip_serializing_if = "compact::off")]
    #[ts(optional, as = "Option<bool>")]
    pub sessions: bool,
    /// Nguồn mà code được sinh ra từ đó.
    #[serde(skip_serializing_if = "compact::none")]
    #[ts(optional)]
    pub from: Option<MockFrom>,
    pub scenarios: Vec<MockScenario>,
    /// Các file trong `lib/`. Chỉ có ở bản đọc từ thư mục của mock; bản đọc riêng từ YAML để
    /// `null`, và ghi bản đó không đụng tới file nào.
    #[serde(skip_serializing_if = "compact::none")]
    #[ts(optional)]
    pub helpers: Option<Vec<MockHelper>>,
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
            answers: MockAnswers::default(),
            max_body: None,
            sessions: false,
            from: None,
            helpers: None,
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
    /// Nội dung file `<tên>.js`. `null` khi chưa đọc từ thư mục, hoặc kịch bản không có code.
    #[serde(skip_serializing_if = "compact::none")]
    #[ts(optional)]
    pub code: Option<String>,
}

/// Mock trả lời bằng gì.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum MockAnswers {
    #[default]
    Examples,
    Code,
}

/// Một file dùng chung trong `lib/`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockHelper {
    /// Tên file không kèm `.js`.
    pub name: String,
    pub code: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum MockSourceKind {
    #[default]
    Collection,
    /// File hoặc link tới tài liệu mô tả API.
    Spec,
    /// Bảng CSV hoặc JSON.
    Rows,
    /// Giỏ hàng mẫu.
    Sample,
    /// Dataset của workspace, hoặc file dataset.
    Dataset,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum MockMode {
    /// Mỗi địa chỉ một câu trả lời cố định.
    #[default]
    Static,
    /// Tạo, sửa, xóa được và nhớ dữ liệu.
    Stateful,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockFrom {
    pub kind: MockSourceKind,
    /// ID collection, đường dẫn hay link. Nhiều file dữ liệu thì mỗi dòng một đường dẫn.
    #[serde(rename = "ref", skip_serializing_if = "compact::blank")]
    pub source: String,
    pub mode: MockMode,
    /// Băm của các file đã sinh lần gần nhất.
    #[serde(skip_serializing_if = "compact::blank")]
    pub hash: String,
    /// Nguồn đổi mà code chưa bị sửa tay thì sinh lại luôn.
    #[serde(skip_serializing_if = "compact::off")]
    pub sync: bool,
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

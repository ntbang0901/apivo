use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::compact;

/// Khi nào thì thôi chạy tiếp.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunStop {
    #[default]
    Never,
    /// Không gửi được, script lỗi hoặc test hỏng.
    OnFailure,
    /// Chỉ khi không gửi được hoặc script lỗi.
    OnError,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunCookies {
    /// Kho cookie của workspace, như khi gửi từng request.
    #[default]
    Shared,
    /// Một kho trống chỉ dùng cho lần chạy này.
    Own,
}

/// Body của response nào được giữ lại để xem.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunBodies {
    #[default]
    All,
    Failed,
    None,
}

/// Dòng dữ liệu lấy từ một view của dataset trong workspace.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct RunRows {
    /// ID của dataset.
    pub dataset: String,
    /// ID hoặc tên view; của nguồn thì là mọi dòng của nguồn.
    pub view: String,
    /// Giá trị cho các `?` trong view, được có biến.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub params: Vec<String>,
}

/// Số vòng nhiều hơn số dòng thì các vòng sau lấy gì.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RunBeyond {
    #[default]
    Last,
    Loop,
    Stop,
}

/// Một địa chỉ gốc được trỏ vào mock.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct RunMock {
    /// Địa chỉ gốc như ghi trong request, ví dụ `{{baseUrl}}`.
    pub url: String,
    /// ID của mock.
    pub mock: String,
    /// Trống là kịch bản mặc định của mock.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub scenario: String,
}

/// Cách chạy một collection, một folder hay vài request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RunConfig {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    /// ID của folder và request được chạy. Trống là cả collection.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub items: Vec<String>,
    /// ID của những request bị bỏ dấu chọn.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub skip: Vec<String>,
    /// ID của các request theo thứ tự chạy. Trống là theo thứ tự trong cây.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub order: Vec<String>,
    /// Chỉ chạy request mang một trong các nhãn này, hoặc nằm trong folder mang nhãn đó.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub tags: Vec<String>,
    /// Bỏ qua request mang một trong các nhãn này.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub skip_tags: Vec<String>,
    /// `null` là theo môi trường đang bật, chuỗi trống là không dùng môi trường nào.
    #[serde(skip_serializing_if = "compact::none")]
    pub environment: Option<String>,
    /// `null` là theo số dòng của file dữ liệu.
    #[serde(skip_serializing_if = "compact::none")]
    pub iterations: Option<u32>,
    /// File CSV hoặc JSON. Nằm trong workspace thì là đường dẫn tính từ thư mục workspace.
    #[serde(skip_serializing_if = "compact::blank")]
    pub data: String,
    /// Thay cho `data`: mỗi vòng một dòng của view.
    #[serde(skip_serializing_if = "compact::none")]
    pub rows: Option<RunRows>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub beyond: RunBeyond,
    /// Nghỉ giữa hai request.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub delay_ms: u32,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub stop: RunStop,
    /// Số lần gửi lại một request bị hỏng.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub retry_times: u32,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub retry_wait_ms: u32,
    /// Mã 400 trở lên cũng tính là hỏng và phải gửi lại.
    #[serde(skip_serializing_if = "compact::off")]
    pub retry_on_error_status: bool,
    /// Giới hạn cho cả lần chạy, 0 là không giới hạn.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub timeout_ms: u32,
    /// Số vòng chạy cùng lúc.
    #[serde(skip_serializing_if = "one")]
    pub threads: u32,
    /// ID của những folder và request không phụ thuộc nhau, nên chạy cùng lúc được trong một vòng.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub together: Vec<String>,
    /// Như `together` nhưng chọn bằng nhãn.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub together_tags: Vec<String>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub cookies: RunCookies,
    /// Các vòng chạy cùng lúc dùng chung một kho cookie.
    #[serde(skip_serializing_if = "compact::off")]
    pub threads_share_cookies: bool,
    /// Giữ những gì script đổi trong biến sau khi chạy xong.
    #[serde(skip_serializing_if = "compact::on")]
    pub keep_variables: bool,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub bodies: RunBodies,
    /// Địa chỉ gốc nào được mock trả lời thay trong lần chạy.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mocks: Vec<RunMock>,
    /// Như `RequestDoc::extra`.
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            items: vec![],
            skip: vec![],
            order: vec![],
            tags: vec![],
            skip_tags: vec![],
            environment: None,
            iterations: None,
            data: String::new(),
            rows: None,
            beyond: RunBeyond::default(),
            delay_ms: 0,
            stop: RunStop::default(),
            retry_times: 0,
            retry_wait_ms: 0,
            retry_on_error_status: false,
            timeout_ms: 0,
            threads: 1,
            together: vec![],
            together_tags: vec![],
            cookies: RunCookies::default(),
            threads_share_cookies: false,
            keep_variables: true,
            bodies: RunBodies::default(),
            mocks: vec![],
            extra: Map::new(),
        }
    }
}

fn one(threads: &u32) -> bool {
    compact::is_on() && *threads <= 1
}

impl RunConfig {
    /// Mọi ID của phần tử khác mà cấu hình này nhắc tới.
    pub(crate) fn targets(&mut self) -> impl Iterator<Item = &mut String> {
        let Self {
            items,
            skip,
            order,
            together,
            environment,
            rows,
            mocks,
            ..
        } = self;
        [items, skip, order, together]
            .into_iter()
            .flatten()
            .chain(environment)
            .chain(rows.as_mut().map(|rows| &mut rows.dataset))
            .chain(mocks.iter_mut().map(|one| &mut one.mock))
    }
}

/// Request này có được chọn theo nhãn không. `tags` là nhãn của nó và của mọi cấp chứa nó.
pub fn picked_by_tags(config: &RunConfig, tags: &[String]) -> bool {
    let has = |wanted: &[String]| wanted.iter().any(|tag| tags.contains(tag));
    (config.tags.is_empty() || has(&config.tags)) && !has(&config.skip_tags)
}

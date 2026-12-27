use std::{collections::HashMap, path::PathBuf, sync::Arc, time::Duration};

use s1post_cookies::Jar;
use s1post_core::Scope;
use s1post_http::{ClientConfig, Detour, Upgrade};
use s1post_model::Settings;

use crate::{
    CookieGate,
    call::{Caller, Viewer},
    datasets::Datasets,
    files::FileAccess,
    plan::Selection,
    rows::{Beyond, Rows},
    saved::{Errand, SavedRequests},
    tokens::{MemoryTokens, Tokens},
    vault::Vault,
};

/// Phần dựng một lần rồi dùng cho nhiều lần chạy.
#[derive(Clone)]
pub struct RunnerConfig {
    /// Mục `cookies` trong này bị thay bằng `jar`.
    pub client: ClientConfig,
    pub jar: Arc<Jar>,
    pub files: FileAccess,
    pub user_agent: String,
    /// Tên header nhận một mã ngẫu nhiên cho mỗi request. `None` là không gửi.
    pub request_id_header: Option<String>,
    /// Các biến dùng được qua `{{env:TÊN}}`. Người gọi chọn đưa vào những gì, vì collection của
    /// người khác có thể gửi chúng đi.
    pub environment: HashMap<String, String>,
    pub aws: Option<AwsSource>,
    /// Giới hạn kích thước response đã giải nén.
    pub max_body: Option<u64>,
    /// Giới hạn phần header của response.
    pub max_headers: Option<usize>,
    /// Bộ nhớ cho các script của một lần chạy, tính bằng byte. Script đọc response lớn thì được thêm theo cỡ của nó.
    pub script_memory: Option<usize>,
    /// Token đã lấy. Mặc định chỉ giữ trong bộ nhớ.
    pub tokens: Arc<Tokens>,
    /// Nói thêm khi phải có người đăng nhập, vì cách làm tùy nơi đang chạy.
    pub login_hint: Option<&'static str>,
}

impl RunnerConfig {
    pub fn new(files: FileAccess) -> Self {
        Self {
            client: ClientConfig::default(),
            jar: Arc::default(),
            files,
            user_agent: concat!("s1post/", env!("CARGO_PKG_VERSION")).to_owned(),
            request_id_header: None,
            environment: HashMap::new(),
            aws: None,
            max_body: None,
            max_headers: None,
            script_memory: None,
            tokens: Arc::new(Tokens::new(MemoryTokens::default())),
            login_hint: None,
        }
    }
}

/// Nơi đọc profile của AWS CLI.
#[derive(Clone, Debug)]
pub struct AwsSource {
    /// Thường là `~/.aws`.
    pub directory: PathBuf,
    /// Profile cho mọi request để trống khóa, thắng profile ghi trong request. `None` là theo từng
    /// request.
    pub profile: Option<String>,
}

/// Cài đặt cho một lần chạy.
#[derive(Clone, Debug, Default)]
pub struct RunOptions {
    pub environment: Scope,
    pub globals: Scope,
    pub selection: Selection,
    /// Mỗi vòng lặp dùng một dòng.
    pub data: Rows,
    pub beyond: Beyond,
    /// `None` là theo số dòng dữ liệu, không có dữ liệu thì một vòng.
    pub iterations: Option<u32>,
    /// Chỉ chạy những chỗ này, dùng để chạy lại cái hỏng. Trống là chạy hết.
    pub picks: Vec<Pick>,
    pub parallel: Parallel,
    /// Nghỉ trước mỗi request, trừ request đầu tiên.
    pub delay: Duration,
    pub limits: Limits,
    /// Cài đặt gửi cho cả lần chạy. Cài đặt trong collection thắng.
    pub settings: Settings,
    /// Bỏ proxy đã lưu trong collection, khi người chạy tự chọn đường đi.
    pub ignore_saved_proxy: bool,
    pub stop_on_failure: bool,
    /// Chỉ dừng khi không gửi được hoặc script lỗi, test hỏng vẫn chạy tiếp.
    pub stop_on_error: bool,
    /// Không gửi request còn biến chưa khai báo.
    pub require_variables: bool,
    pub retry: Option<Retry>,
    /// Dựng và ký request nhưng không gửi gì, kể cả từ script.
    pub preview: bool,
    /// Câu trả lời cho các biến dạng `{{?Mã OTP}}`, theo tên câu hỏi.
    pub answers: HashMap<String, String>,
    /// Nơi tìm request và response nằm ngoài lần chạy này. `None` là chỉ biết collection đang chạy.
    pub saved_requests: Option<Arc<dyn SavedRequests>>,
    /// Lần chạy này có phải do request khác đang chờ nó không.
    pub errand: Errand,
    /// Nơi lấy `{{vault:tên}}` và `pm.vault`. `None` là không có két.
    pub vault: Option<Arc<dyn Vault>>,
    /// Ai cho phép script đọc cookie của máy khác. `None` là đọc được hết.
    pub cookie_gate: Option<Arc<dyn CookieGate>>,
    /// Nơi `pm.datasets` hỏi. `None` là không có dataset.
    pub datasets: Option<Arc<dyn Datasets>>,
    /// Giá trị cho `{{tên}}` mà không biến nào có: tên dataset, nguồn, view ra ID của chúng.
    pub names: Arc<HashMap<String, String>>,
    /// Lần gửi của chính request được chọn xin đổi giao thức. Request do script gửi và lần xin token
    /// vẫn là HTTP thường.
    pub upgrade: Option<Upgrade>,
    /// Người xem và điều khiển lời gọi không phải HTTP của request được chọn.
    pub viewer: Option<Viewer>,
    /// Hỏi trước cả những câu nằm trong tài liệu của mục không phải HTTP. Chỉ bật khi người dùng gọi
    /// tay mục đó, vì lần chạy bỏ qua nó.
    pub asks_calls: bool,
    /// Ai gọi được các mục không phải HTTP. Không có thì mục đó bị bỏ qua.
    pub callers: Vec<Arc<dyn Caller>>,
    /// Địa chỉ gốc được trả lời ở nơi khác, ví dụ mock chạy riêng cho lần chạy này.
    pub detours: Vec<Detour>,
}

/// Vài request của một vòng. Chúng vẫn nhận đúng dòng dữ liệu của vòng đó.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pick {
    pub iteration: u32,
    /// Như trong [`Selection`].
    pub items: Vec<String>,
}

/// Chạy nhiều thứ cùng lúc.
///
/// Mỗi vòng khi đó bắt đầu từ đúng những biến của lúc đầu và không thấy vòng khác sửa gì.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parallel {
    /// Số request được chạy cùng lúc, cũng là số vòng được chạy cùng lúc. 0 và 1 là lần lượt.
    pub threads: u32,
    /// Những folder và request không phụ thuộc nhau. Đứng liền nhau trong một vòng thì chúng chạy cùng lúc.
    pub together: Vec<String>,
    /// Mọi luồng dùng chung kho cookie của `Runner`. Không thì mỗi luồng có một bản riêng, chạy xong thì bỏ.
    pub shared_cookies: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Limits {
    pub total: Option<Duration>,
    pub request: Option<Duration>,
    pub script: Option<Duration>,
}

/// Chạy lại một request bị hỏng, kể cả script của nó. Dùng để chờ một việc chạy nền hoàn tất.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retry {
    /// Số lần chạy lại, chưa tính lần đầu.
    pub times: u32,
    pub wait: Duration,
    /// Coi mã từ 400 trở lên là hỏng.
    pub on_error_status: bool,
}

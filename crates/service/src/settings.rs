use std::collections::BTreeMap;

use s1post_local::Db;
use s1post_store::{HttpChoice, SendSettings, UrlRules};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::{ApiError, domain::vault::VaultSettings};

const KEY: &str = "settings";

/// Lists keyed by name, replaced as a whole rather than merged entry by entry.
const WHOLE: [&str; 1] = ["shortcuts"];

/// Merges field by field, down into groups. `null` removes a field to get its default back.
pub(crate) fn merge(into: &mut Map<String, Value>, change: Map<String, Value>) {
    for (key, value) in change {
        match (into.get_mut(&key), value) {
            (Some(Value::Object(old)), Value::Object(new)) if !WHOLE.contains(&key.as_str()) => {
                merge(old, new);
            }
            (_, Value::Null) => {
                into.remove(&key);
            }
            (_, value) => {
                into.insert(key, value);
            }
        }
    }
}

/// Cài đặt của cả app. Mục nào thiếu trong bản đã lưu thì lấy giá trị mặc định.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    /// Theo máy thì dùng `day_theme` và `night_theme`, còn lại luôn dùng `fixed_theme`.
    pub theme: ThemeChoice,
    /// ID theme dùng khi không theo máy. Trống hay không có trong bản đang chạy thì giao diện lấy
    /// theme mặc định cùng sáng tối với `theme`, và giữ nguyên chữ ở đây.
    pub fixed_theme: String,
    pub day_theme: String,
    pub night_theme: String,
    pub language: Language,
    /// Cỡ của cả giao diện, tính bằng phần trăm.
    pub zoom: u16,
    pub request_layout: RequestLayout,
    /// Bảng biến hiện một cột giá trị, hay hai cột Initial và Current.
    pub variable_columns: VariableColumns,
    /// Hiện tên method hoặc biểu tượng cạnh tên tab.
    pub tab_icons: bool,
    /// Hết chỗ thì xếp tab thành nhiều hàng thay vì cuộn ngang.
    pub wrap_tabs: bool,
    /// Bấm một lần vào request chỉ mở tạm; tab đó bị thay khi mở request khác mà chưa sửa gì.
    pub preview_tabs: bool,
    /// Hỏi khi đóng tab còn thay đổi chưa lưu. Tắt thì giữ thay đổi đó làm bản nháp.
    pub confirm_close: bool,
    pub auto_save: bool,
    pub editor: EditorSettings,
    /// Cách gửi mặc định. Collection, folder và request đặt khác đi được.
    pub send: SendSettings,
    /// Mili giây, 0 là không giới hạn.
    pub script_timeout_ms: u32,
    /// MB, 0 là không giới hạn.
    pub max_response_mb: u32,
    /// Tự thêm header `Cache-Control: no-cache`.
    pub send_no_cache: bool,
    pub response: ResponseSettings,
    /// Tên header mang mã riêng của mỗi lần gửi. Trống là không gửi.
    pub request_id_header: String,
    pub files: FileSettings,
    pub proxy: ProxySettings,
    pub certificates: Vec<ClientCertificate>,
    /// File PEM chứa CA tin thêm.
    pub ca_files: Vec<String>,
    /// Ghi khóa phiên TLS ra file này để Wireshark giải mã được.
    pub tls_key_log: String,
    /// Rời ô địa chỉ của request gRPC thì tự hỏi server danh sách method.
    pub grpc_reflection: bool,
    pub history: HistorySettings,
    pub runs: RunSettings,
    pub monitors: MonitorSettings,
    pub datasets: DatasetSettings,
    pub changes: ChangeSettings,
    pub mocks: MockSettings,
    pub vault: VaultSettings,
    /// Số ngày giữ thứ đã xóa trong thùng rác, 0 là giữ mãi.
    pub trash_days: u32,
    /// Phím tắt người dùng đổi: tên lệnh sang tổ hợp phím. Chuỗi trống là tắt phím tắt đó.
    pub shortcuts: BTreeMap<String, String>,
    /// Tắt hết phím tắt của app. Menu và bảng lệnh vẫn dùng được.
    pub shortcuts_on: bool,
    /// Cách nghe tin từ server đồng bộ.
    pub sync_listen: SyncListen,
    /// Tự hỏi nơi phát hành xem có bản mới không. Chỉ hỏi, không tự tải.
    pub check_updates: bool,
    pub intro: IntroSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            fixed_theme: String::new(),
            day_theme: "cam-sang".into(),
            night_theme: "cam-toi".into(),
            language: Language::En,
            zoom: 100,
            request_layout: RequestLayout::Rows,
            variable_columns: VariableColumns::One,
            tab_icons: true,
            wrap_tabs: false,
            preview_tabs: true,
            confirm_close: true,
            auto_save: false,
            editor: EditorSettings::default(),
            send: standard_send(),
            script_timeout_ms: 0,
            max_response_mb: 200,
            send_no_cache: true,
            response: ResponseSettings::default(),
            request_id_header: String::new(),
            files: FileSettings::default(),
            proxy: ProxySettings::default(),
            certificates: vec![],
            ca_files: vec![],
            tls_key_log: String::new(),
            grpc_reflection: true,
            history: HistorySettings::default(),
            runs: RunSettings::default(),
            monitors: MonitorSettings::default(),
            datasets: DatasetSettings::default(),
            changes: ChangeSettings::default(),
            mocks: MockSettings::default(),
            vault: VaultSettings::default(),
            trash_days: 30,
            shortcuts: BTreeMap::new(),
            shortcuts_on: true,
            sync_listen: SyncListen::Auto,
            check_updates: true,
            intro: IntroSettings::default(),
        }
    }
}

/// Ghi rõ từng mục thay vì để trống, để giao diện nói được mặc định đang là gì. Các giá trị này
/// trùng với cách gửi của engine khi không đặt gì.
fn standard_send() -> SendSettings {
    SendSettings {
        http_version: Some(HttpChoice::Http1),
        verify_tls: Some(true),
        follow_redirects: Some(true),
        max_redirects: Some(10),
        keep_method: Some(false),
        keep_authorization: Some(false),
        send_referer: Some(true),
        url_rules: Some(UrlRules::New),
        encode_url: Some(true),
        use_cookies: Some(true),
        always_send_body: Some(false),
        lenient_parsing: Some(false),
        server_cipher_order: Some(false),
        timeout_ms: Some(0),
        ..SendSettings::default()
    }
}

/// Mục để trống nhận lại giá trị mặc định.
fn complete(send: SendSettings) -> SendSettings {
    let standard = standard_send();
    SendSettings {
        http_version: send.http_version.or(standard.http_version),
        verify_tls: send.verify_tls.or(standard.verify_tls),
        follow_redirects: send.follow_redirects.or(standard.follow_redirects),
        max_redirects: send.max_redirects.or(standard.max_redirects),
        keep_method: send.keep_method.or(standard.keep_method),
        keep_authorization: send.keep_authorization.or(standard.keep_authorization),
        send_referer: send.send_referer.or(standard.send_referer),
        url_rules: send.url_rules.or(standard.url_rules),
        encode_url: send.encode_url.or(standard.encode_url),
        use_cookies: send.use_cookies.or(standard.use_cookies),
        always_send_body: send.always_send_body.or(standard.always_send_body),
        lenient_parsing: send.lenient_parsing.or(standard.lenient_parsing),
        server_cipher_order: send.server_cipher_order.or(standard.server_cipher_order),
        timeout_ms: send.timeout_ms.or(standard.timeout_ms),
        ..send
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ThemeChoice {
    /// Sáng tối theo máy.
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    /// Theo ngôn ngữ của hệ điều hành.
    System,
    Vi,
    En,
}

/// Response nằm dưới request, nằm bên phải, hay tùy bề ngang còn lại.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RequestLayout {
    Rows,
    Columns,
    Auto,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum VariableColumns {
    One,
    Two,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct EditorSettings {
    /// Trống là font chữ đều nét đi kèm app.
    pub font_family: String,
    pub font_size: u16,
    pub indent: u16,
    pub use_tabs: bool,
    pub word_wrap: bool,
    pub line_numbers: bool,
    pub close_brackets: bool,
    pub close_quotes: bool,
    /// Gợi ý tên biến và hàm khi gõ `{{`.
    pub variable_suggestions: bool,
    pub vim: bool,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            font_family: String::new(),
            font_size: 12,
            indent: 4,
            use_tabs: false,
            word_wrap: true,
            line_numbers: true,
            close_brackets: true,
            close_quotes: true,
            variable_suggestions: true,
            vim: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct FileSettings {
    /// Cho request gửi cả file nằm ngoài thư mục workspace. Tắt theo mặc định, vì collection của
    /// người khác có thể gửi file riêng của bạn đi.
    pub allow_outside: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SyncListen {
    /// Treo một câu hỏi để server báo ngay khi có gì mới.
    Auto,
    /// Chỉ hỏi ngắn mỗi 30 giây, cho mạng cắt kết nối dài.
    Poll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ProxyMode {
    /// Proxy của hệ điều hành và các biến `HTTP_PROXY`, `HTTPS_PROXY`.
    System,
    Custom,
    Off,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ProxySettings {
    pub mode: ProxyMode,
    /// `http`, `socks4`, `socks4a`, `socks5` hoặc `socks5h`.
    pub kind: String,
    pub host: String,
    pub port: u16,
    /// Mật khẩu không nằm ở đây: nó được mã hóa và đặt bằng `settings.setSecret`.
    pub username: String,
    /// Địa chỉ đi thẳng, không qua proxy.
    pub bypass: Vec<String>,
    /// Đi qua đường hầm `CONNECT` cả với `http://`.
    pub tunnel: bool,
}

impl Default for ProxySettings {
    fn default() -> Self {
        Self {
            mode: ProxyMode::System,
            kind: "http".into(),
            host: String::new(),
            port: 8080,
            username: String::new(),
            bypass: vec![],
            tunnel: false,
        }
    }
}

/// Chứng chỉ client cho những địa chỉ khớp mẫu.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ClientCertificate {
    pub id: String,
    /// Ví dụ `https://*.example.com`.
    pub host: String,
    pub cert: String,
    /// Trống khi khóa nằm chung file với chứng chỉ, hoặc khi dùng file PFX.
    pub key: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct HistorySettings {
    pub enabled: bool,
    pub save_responses: bool,
    /// Response lớn hơn mức này (MB) thì chỉ lưu mã trạng thái và header. 0 là không giới hạn.
    pub max_response_mb: u32,
    /// Số lần gửi được giữ, chưa tính những lần đã ghim.
    pub keep: u32,
}

impl Default for HistorySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            save_responses: true,
            max_response_mb: 5,
            keep: 1000,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RunSettings {
    /// Số lần chạy collection được giữ lại.
    pub keep: u32,
}

impl Default for RunSettings {
    fn default() -> Self {
        Self { keep: 50 }
    }
}

/// Giữ lại bao nhiêu từ những lượt của mỗi monitor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MonitorSettings {
    /// Số lần chạy gần nhất còn xem được chi tiết.
    pub keep_runs: u32,
    /// Số lần chạy hỏng gần nhất còn xem được chi tiết.
    pub keep_bad: u32,
    /// Số ngày giữ kết quả từng lượt.
    pub keep_days: u32,
}

impl Default for MonitorSettings {
    fn default() -> Self {
        Self {
            keep_runs: 50,
            keep_bad: 200,
            keep_days: 90,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct DatasetSettings {
    /// Tổng cỡ nhiều nhất của các bản đệm file dữ liệu, tính bằng GB.
    pub cache_gb: u16,
}

impl Default for DatasetSettings {
    fn default() -> Self {
        Self { cache_gb: 10 }
    }
}

/// Lịch sử thay đổi mà app tự giữ trên máy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ChangeSettings {
    /// Số bản giữ cho mỗi phần tử, 0 là không giới hạn.
    pub keep: u32,
    /// Số ngày giữ, 0 là giữ mãi.
    pub days: u32,
}

impl Default for ChangeSettings {
    fn default() -> Self {
        Self {
            keep: 100,
            days: 90,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MockSettings {
    /// Số lần chạy được giữ lại của mỗi mock.
    pub keep: u32,
}

impl Default for MockSettings {
    fn default() -> Self {
        Self { keep: 20 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ResponseSettings {
    /// Thử đọc body như JSON trước, bất kể server khai loại gì.
    pub json_first: bool,
    /// Link mở từ response mang theo header của request, chỉ khi cùng máy chủ.
    pub keep_link_headers: bool,
}

/// Phần giới thiệu cho người mở app lần đầu. Đây là việc app nhớ chứ không phải thứ người dùng chỉnh, nên
/// không theo file cài đặt sang máy khác.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct IntroSettings {
    /// Bước đang đứng, để tắt giữa chừng thì lần sau vào lại đúng đó. 0 là chưa từng hiện.
    pub step: u8,
    /// Đã đi hết, đã bỏ qua, hoặc máy này đã dùng app từ trước.
    pub done: bool,
    /// Còn nợ một lời mời dạo một vòng, đưa ra sau response đầu tiên.
    pub tour_due: bool,
}

impl HistorySettings {
    /// Có lưu body dài chừng này không.
    pub(crate) fn saves(&self, bytes: usize) -> bool {
        let limit = self.max_response_mb as usize * 1024 * 1024;
        self.save_responses && (limit == 0 || bytes <= limit)
    }
}

impl AppSettings {
    pub(crate) fn load(db: &Db) -> Result<Self, ApiError> {
        let saved = db.state("", KEY)?;
        // Bản cũ có mục không còn đọc được thì quay về mặc định, còn hơn không mở được app.
        let settings: Self = saved
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default();
        Ok(settings.complete())
    }

    pub(crate) fn complete(mut self) -> Self {
        self.send = complete(self.send);
        // File cài đặt sửa tay có thể mang số làm chữ bé tới mức không ai bấm lại được.
        self.zoom = self.zoom.clamp(60, 200);
        self.editor.font_size = self.editor.font_size.clamp(6, 40);
        self.editor.indent = self.editor.indent.clamp(1, 8);
        self.datasets.cache_gb = self.datasets.cache_gb.clamp(1, 200);
        self
    }

    pub(crate) fn save(&self, db: &Db) -> Result<(), ApiError> {
        Ok(db.set_state("", KEY, Some(&serde_json::to_value(self)?))?)
    }
}

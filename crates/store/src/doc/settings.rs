use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::compact;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum HttpChoice {
    #[serde(rename = "1.1")]
    Http1,
    #[serde(rename = "2")]
    Http2,
    /// Dùng HTTP/2 khi server nhận.
    #[serde(rename = "auto")]
    Auto,
}

/// Proxy riêng của một collection hoặc folder. Tên đăng nhập và mật khẩu nên là `{{biến}}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum ProxyChoice {
    /// Đi thẳng.
    Direct,
    Custom {
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        username: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        password: Option<String>,
    },
}

/// Bộ xử lý URL của Postman mà request được gửi theo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum UrlRules {
    New,
    Old,
}

/// Cách gửi. Mục nào `null` thì lấy của cấp cha, rồi tới cài đặt chung của app.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SendSettings {
    #[serde(skip_serializing_if = "compact::none")]
    pub http_version: Option<HttpChoice>,
    #[serde(skip_serializing_if = "compact::none")]
    pub verify_tls: Option<bool>,
    #[serde(skip_serializing_if = "compact::none")]
    pub follow_redirects: Option<bool>,
    #[serde(skip_serializing_if = "compact::none")]
    pub max_redirects: Option<u32>,
    /// Giữ method cũ thay vì đổi thành GET khi được chuyển hướng.
    #[serde(skip_serializing_if = "compact::none")]
    pub keep_method: Option<bool>,
    /// Vẫn gửi `Authorization` khi được chuyển sang máy chủ khác.
    #[serde(skip_serializing_if = "compact::none")]
    pub keep_authorization: Option<bool>,
    #[serde(skip_serializing_if = "compact::none")]
    pub send_referer: Option<bool>,
    #[serde(skip_serializing_if = "compact::none")]
    pub url_rules: Option<UrlRules>,
    #[serde(skip_serializing_if = "compact::none")]
    pub encode_url: Option<bool>,
    #[serde(skip_serializing_if = "compact::none")]
    pub use_cookies: Option<bool>,
    /// Gửi body cả với GET, HEAD và các method thường không có body.
    #[serde(skip_serializing_if = "compact::none")]
    pub always_send_body: Option<bool>,
    /// Chấp nhận response viết sai chuẩn HTTP.
    #[serde(skip_serializing_if = "compact::none")]
    pub lenient_parsing: Option<bool>,
    #[serde(skip_serializing_if = "compact::none")]
    pub server_cipher_order: Option<bool>,
    #[serde(skip_serializing_if = "compact::none")]
    pub timeout_ms: Option<u32>,
    /// `None` là theo cấp trên, rồi tới proxy của app.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub proxy: Option<ProxyChoice>,
    /// `TLSv1`, `TLSv1_1`, `TLSv1_2`, `TLSv1_3`.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub disabled_tls: Vec<String>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub ciphers: Vec<String>,
    /// Tên viết thường của các header app không được tự thêm.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub hidden_headers: Vec<String>,
    /// Cài đặt khác có trong file Postman, giữ để xuất lại không mất.
    #[serde(skip_serializing_if = "Map::is_empty")]
    #[ts(skip)]
    pub other: Map<String, Value>,
}

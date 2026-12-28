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
    /// Use HTTP/2 when the server accepts it.
    #[serde(rename = "auto")]
    Auto,
}

/// A proxy for one collection or folder. User name and password should be `{{variable}}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum ProxyChoice {
    /// Connect directly.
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

/// Which URL handling the request is sent with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum UrlRules {
    New,
    Old,
}

/// How to send. An entry that is `null` takes the parent's, then the app's general settings.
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
    /// Keep the original method instead of switching to GET on a redirect.
    #[serde(skip_serializing_if = "compact::none")]
    pub keep_method: Option<bool>,
    /// Still send `Authorization` when redirected to another host.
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
    /// Send the body even with GET, HEAD and methods that usually have none.
    #[serde(skip_serializing_if = "compact::none")]
    pub always_send_body: Option<bool>,
    /// Accept responses that break the HTTP standard.
    #[serde(skip_serializing_if = "compact::none")]
    pub lenient_parsing: Option<bool>,
    #[serde(skip_serializing_if = "compact::none")]
    pub server_cipher_order: Option<bool>,
    #[serde(skip_serializing_if = "compact::none")]
    pub timeout_ms: Option<u32>,
    /// `None` follows the level above, then the app's proxy.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub proxy: Option<ProxyChoice>,
    /// `TLSv1`, `TLSv1_1`, `TLSv1_2`, `TLSv1_3`.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub disabled_tls: Vec<String>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub ciphers: Vec<String>,
    /// Lowercase names of headers the app must not add on its own.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub hidden_headers: Vec<String>,
    /// Other settings from the collection file, kept so exporting loses nothing.
    #[serde(skip_serializing_if = "Map::is_empty")]
    #[ts(skip)]
    pub other: Map<String, Value>,
}

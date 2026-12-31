use std::collections::BTreeMap;

use apivo_local::Db;
use apivo_store::{HttpChoice, SendSettings, UrlRules};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::{ApiError, domain::vault::VaultSettings};

const KEY: &str = "settings";

/// Lists keyed by name, replaced as a whole rather than merged entry by entry.
const WHOLE: [&str; 1] = ["shortcuts"];

/// Theme ids that releases up to 0.2 wrote into settings, and what each is called now.
const RENAMED_THEMES: [(&str, &str); 9] = [
    ("cam-sang", "ember-light"),
    ("cam-toi", "ember-dark"),
    ("ro-net-sang", "high-contrast-light"),
    ("ro-net-toi", "high-contrast-dark"),
    ("solarized-sang", "solarized-light"),
    ("solarized-toi", "solarized-dark"),
    ("suong-som", "morning-mist"),
    ("vai-cham", "indigo-cloth"),
    ("neon-than", "neon-charcoal"),
];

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

/// App-wide settings. Entries missing from the saved copy take defaults.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    /// Following the system uses `day_theme` and `night_theme`, otherwise always `fixed_theme`.
    pub theme: ThemeChoice,
    /// Theme used when not following the system. Empty or unknown to this build, the UI takes the
    /// default matching `theme`'s light or dark, and keeps the text here.
    pub fixed_theme: String,
    pub day_theme: String,
    pub night_theme: String,
    pub language: Language,
    /// Zoom of the whole UI, in percent.
    pub zoom: u16,
    pub request_layout: RequestLayout,
    /// The variables table shows one value column, or Initial and Current.
    pub variable_columns: VariableColumns,
    /// Show the method name or icon beside tab names.
    pub tab_icons: bool,
    /// When out of room wrap tabs onto rows instead of scrolling.
    pub wrap_tabs: bool,
    /// A single click opens a request temporarily; the tab is replaced by another if unchanged.
    pub preview_tabs: bool,
    /// Ask when closing a tab with unsaved changes. Off keeps them as a draft.
    pub confirm_close: bool,
    pub auto_save: bool,
    pub editor: EditorSettings,
    /// Default sending options. Collections, folders and requests can override.
    pub send: SendSettings,
    /// Milliseconds, 0 means no limit.
    pub script_timeout_ms: u32,
    /// MB, 0 means no limit.
    pub max_response_mb: u32,
    /// Add a `Cache-Control: no-cache` header.
    pub send_no_cache: bool,
    pub response: ResponseSettings,
    /// Name of the header carrying a unique ID per send. Empty sends none.
    pub request_id_header: String,
    pub files: FileSettings,
    pub proxy: ProxySettings,
    pub certificates: Vec<ClientCertificate>,
    /// PEM file with extra trusted CAs.
    pub ca_files: Vec<String>,
    /// Write TLS session keys to this file for Wireshark.
    pub tls_key_log: String,
    /// Leaving a gRPC request's address field asks the server for its methods.
    pub grpc_reflection: bool,
    pub history: HistorySettings,
    pub runs: RunSettings,
    pub monitors: MonitorSettings,
    pub datasets: DatasetSettings,
    pub changes: ChangeSettings,
    pub mocks: MockSettings,
    pub vault: VaultSettings,
    /// Days to keep deleted things in the trash, 0 forever.
    pub trash_days: u32,
    /// Shortcuts the user changed: command name to keys. An empty string disables it.
    pub shortcuts: BTreeMap<String, String>,
    /// Disable all app shortcuts. Menus and the command palette still work.
    pub shortcuts_on: bool,
    /// How to listen to the sync server.
    pub sync_listen: SyncListen,
    /// Check the release site for a new version. Only asks, never downloads.
    pub check_updates: bool,
    pub intro: IntroSettings,
    pub agents: AgentSettings,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct AgentSettings {
    /// Off closes the door agents connect through and hides everything about them.
    pub enabled: bool,
    /// Days to keep a conversation in the chat panel, 0 forever.
    pub keep_days: u32,
    /// The buttons that ask an agent, in the Send menu and next to what failed.
    pub quick_actions: bool,
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            quick_actions: true,
            keep_days: 90,
        }
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            fixed_theme: String::new(),
            day_theme: "ember-light".into(),
            night_theme: "ember-dark".into(),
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
            agents: AgentSettings::default(),
        }
    }
}

/// Each entry is written out rather than left empty, so the UI can show the current default. They
/// match what the engine does when nothing is set.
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

/// Empty entries take their defaults again.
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
    /// Light or dark follows the system.
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    /// Follows the operating system language.
    System,
    Vi,
    En,
}

/// Response below the request, to the right, or by the remaining width.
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
    /// Empty uses the bundled monospace font.
    pub font_family: String,
    pub font_size: u16,
    pub indent: u16,
    pub use_tabs: bool,
    pub word_wrap: bool,
    pub line_numbers: bool,
    pub close_brackets: bool,
    pub close_quotes: bool,
    /// Suggest variable and function names when typing `{{`.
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
    /// Lets requests send files outside the workspace. Off by default, since someone else's
    /// collection could send your private files.
    pub allow_outside: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SyncListen {
    /// Hold a request open so the server reports news at once.
    Auto,
    /// Only poll every 30 seconds, for networks cutting long connections.
    Poll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ProxyMode {
    /// The operating system proxy and the `HTTP_PROXY`, `HTTPS_PROXY` variables.
    System,
    Custom,
    Off,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ProxySettings {
    pub mode: ProxyMode,
    /// `http`, `socks4`, `socks4a`, `socks5` or `socks5h`.
    pub kind: String,
    pub host: String,
    pub port: u16,
    /// The password is not here: it is encrypted and set with `settings.setSecret`.
    pub username: String,
    /// Addresses that bypass the proxy.
    pub bypass: Vec<String>,
    /// Tunnel with `CONNECT` even for `http://`.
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

/// Client certificates for addresses matching a pattern.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ClientCertificate {
    pub id: String,
    /// For example `https://*.example.com`.
    pub host: String,
    pub cert: String,
    /// Empty when the key is in the certificate file, or for PFX.
    pub key: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct HistorySettings {
    pub enabled: bool,
    pub save_responses: bool,
    /// Responses larger than this (MB) keep only status and headers. 0 means no limit.
    pub max_response_mb: u32,
    /// Sends kept, pinned ones not counted.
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
    /// Collection runs kept.
    pub keep: u32,
}

impl Default for RunSettings {
    fn default() -> Self {
        Self { keep: 50 }
    }
}

/// How much of each monitor's runs to keep.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MonitorSettings {
    /// Recent runs whose details stay viewable.
    pub keep_runs: u32,
    /// Recent failed runs whose details stay viewable.
    pub keep_bad: u32,
    /// Days to keep run results.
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
    /// Largest total size of data file caches, in GB.
    pub cache_gb: u16,
}

impl Default for DatasetSettings {
    fn default() -> Self {
        Self { cache_gb: 10 }
    }
}

/// Change history the app keeps locally.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ChangeSettings {
    /// Versions kept per item, 0 means no limit.
    pub keep: u32,
    /// Days kept, 0 forever.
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
    /// Runs kept per mock.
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
    /// Try reading bodies as JSON first, whatever the server declares.
    pub json_first: bool,
    /// Links opened from a response carry the request's headers, only to the same host.
    pub keep_link_headers: bool,
}

/// The introduction for first-time users. It is something the app remembers, not a user setting, so
/// it does not travel in the settings file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct IntroSettings {
    /// The current step, to resume there after quitting midway. 0 means never shown.
    pub step: u8,
    /// Finished, skipped, or this machine used the app before.
    pub done: bool,
    /// A tour is still owed, offered after the first response.
    pub tour_due: bool,
}

impl HistorySettings {
    /// Whether bodies of this length are stored.
    pub(crate) fn saves(&self, bytes: usize) -> bool {
        let limit = self.max_response_mb as usize * 1024 * 1024;
        self.save_responses && (limit == 0 || bytes <= limit)
    }
}

impl AppSettings {
    pub(crate) fn load(db: &Db) -> Result<Self, ApiError> {
        let saved = db.state("", KEY)?;
        // An entry an old version wrote that cannot be read falls back to default, which beats not
        // opening.
        let settings: Self = saved
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default();
        Ok(settings.complete())
    }

    pub(crate) fn complete(mut self) -> Self {
        self.send = complete(self.send);
        // A hand-edited settings file could make text so small nobody could click it back.
        self.zoom = self.zoom.clamp(60, 200);
        self.editor.font_size = self.editor.font_size.clamp(6, 40);
        self.editor.indent = self.editor.indent.clamp(1, 8);
        self.datasets.cache_gb = self.datasets.cache_gb.clamp(1, 200);
        for theme in [
            &mut self.fixed_theme,
            &mut self.day_theme,
            &mut self.night_theme,
        ] {
            if let Some((_, now)) = RENAMED_THEMES.iter().find(|(old, _)| old == theme) {
                *theme = (*now).to_owned();
            }
        }
        self
    }

    pub(crate) fn save(&self, db: &Db) -> Result<(), ApiError> {
        Ok(db.set_state("", KEY, Some(&serde_json::to_value(self)?))?)
    }
}

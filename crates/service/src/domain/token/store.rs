//! Token của một workspace: giá trị nằm trong kho mã hóa, phần đọc được nằm trong danh sách.

use s1post_local::TokenRow;
use s1post_oauth::{AwsPortal, Config, Token};
use s1post_runner::{TokenInfo, TokenOrigin, TokenStore};
use s1post_store::new_id;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, App, AppEvent, app::WeakApp};

/// Một token trong danh sách. Không kèm giá trị.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TokenView {
    pub id: String,
    /// Đang được dùng cho mọi request có cùng cách lấy token.
    pub active: bool,
    #[serde(flatten)]
    pub facts: TokenFacts,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct TokenFacts {
    pub name: String,
    pub from: TokenFrom,
    /// Token của ai, khi trong token có ghi.
    pub account: Option<String>,
    pub scope: Option<String>,
    /// Mili giây từ 1970.
    pub obtained_at: i64,
    /// `null` là không rõ.
    pub expires_at: Option<i64>,
    /// Lấy được cái mới mà không cần ai đăng nhập.
    pub can_refresh: bool,
    pub has_id_token: bool,
    pub has_refresh_token: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TokenFrom {
    Provider {
        /// Tên cách lấy như trong file.
        grant: String,
        host: String,
    },
    /// Lấy từ response của một request.
    Request { request: String },
    /// Phiên đăng nhập AWS, dùng để đổi lấy khóa tạm.
    Aws { host: String },
    #[default]
    Unknown,
}

impl From<TokenRow> for TokenView {
    fn from(row: TokenRow) -> Self {
        Self {
            id: row.id,
            active: row.active,
            facts: serde_json::from_value(row.info).unwrap_or_default(),
        }
    }
}

impl TokenFacts {
    fn of(info: &TokenInfo, token: &Token) -> Self {
        let (from, asked) = match &info.origin {
            TokenOrigin::OAuth { grant, host, scope } => {
                let grant = grant.name().to_owned();
                let host = host.clone();
                (TokenFrom::Provider { grant, host }, scope.clone())
            }
            TokenOrigin::Request(id) => (
                TokenFrom::Request {
                    request: id.clone(),
                },
                None,
            ),
            TokenOrigin::AwsSso { host } => (TokenFrom::Aws { host: host.clone() }, None),
        };
        let config = info.config.as_deref();
        Self {
            name: info.name.clone(),
            from,
            account: token.account(),
            scope: token.scope.clone().or(asked),
            obtained_at: token.obtained_at,
            expires_at: token.expiry(config.is_some_and(|config| config.uses_id_token)),
            can_refresh: match config {
                Some(config) => token.refresh.is_some() || !config.grant.needs_person(),
                None => info.portal.is_some() && token.refresh.is_some(),
            },
            has_id_token: token.id.is_some(),
            has_refresh_token: token.refresh.is_some(),
        }
    }
}

/// Phần nằm trong kho mã hóa.
#[derive(Serialize, Deserialize)]
pub(super) struct Sealed {
    pub token: Token,
    pub config: Option<Box<Config>>,
    #[serde(default)]
    pub portal: Option<AwsPortal>,
}

impl Sealed {
    fn text(info: &TokenInfo, token: &Token) -> Result<String, ApiError> {
        Ok(serde_json::to_string(&Self {
            token: token.clone(),
            config: info.config.clone(),
            portal: info.portal.clone(),
        })?)
    }
}

/// Cách engine đọc và ghi token của một workspace.
pub(crate) struct SpaceTokens {
    app: WeakApp,
    workspace: String,
}

impl SpaceTokens {
    pub fn new(app: &App, workspace: &str) -> Self {
        Self {
            app: app.downgrade(),
            workspace: workspace.to_owned(),
        }
    }

    fn app(&self) -> Result<App, String> {
        self.app
            .upgrade()
            .ok_or_else(|| "the app is closing".into())
    }
}

impl TokenStore for SpaceTokens {
    fn load(&self, key: &str) -> Result<Option<Token>, String> {
        let app = self.app()?;
        let row = app.db().active_token(&self.workspace, key);
        let Some(row) = row.map_err(|error| error.to_string())? else {
            return Ok(None);
        };
        let sealed = open(&app, &self.workspace, &row.id).map_err(|error| error.message)?;
        Ok(sealed.map(|sealed| Token {
            place: Some(row.id),
            ..sealed.token
        }))
    }

    fn save(&self, info: &TokenInfo, token: &Token) -> Result<(), String> {
        let app = self.app()?;
        if let Some(id) = &token.place {
            // Người dùng xóa token trong lúc nó đang được làm mới thì nó không quay lại danh sách.
            return replace(&app, &self.workspace, id, info, token)
                .map(|_| ())
                .map_err(|error| error.message);
        }
        let row = app.db().active_token(&self.workspace, &info.key);
        let row = row.map_err(|error| error.to_string())?;
        put(&app, &self.workspace, row.map(|row| row.id), info, token)
            .map(|_| ())
            .map_err(|error| error.message)
    }
}

/// Bản ghi hỏng thì coi như chưa có token, để còn lấy cái mới được.
pub(super) fn open(app: &App, workspace: &str, id: &str) -> Result<Option<Sealed>, ApiError> {
    let text = app.db().token_value(app.key()?, workspace, id)?;
    Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
}

pub(super) fn put(
    app: &App,
    workspace: &str,
    id: Option<String>,
    info: &TokenInfo,
    token: &Token,
) -> Result<TokenView, ApiError> {
    let id = id.unwrap_or_else(new_id);
    let facts = TokenFacts::of(info, token);
    app.db().put_token(
        app.key()?,
        workspace,
        (&id, &info.key),
        &serde_json::to_value(&facts)?,
        &Sealed::text(info, token)?,
    )?;
    app.emit(Some(workspace.to_owned()), AppEvent::TokensChanged);
    Ok(TokenView {
        id,
        active: true,
        facts,
    })
}

/// Ghi token vừa làm mới vào đúng chỗ cũ, giữ nguyên token đang dùng. `false` khi nó đã bị xóa.
pub(super) fn replace(
    app: &App,
    workspace: &str,
    id: &str,
    info: &TokenInfo,
    token: &Token,
) -> Result<bool, ApiError> {
    let facts = serde_json::to_value(TokenFacts::of(info, token))?;
    let sealed = Sealed::text(info, token)?;
    let is_kept = app
        .db()
        .renew_token(app.key()?, workspace, id, &facts, &sealed)?;
    app.emit(Some(workspace.to_owned()), AppEvent::TokensChanged);
    Ok(is_kept)
}

/// Cất token người dùng vừa đăng nhập để lấy. Đăng nhập tài khoản khác thì token cũ vẫn còn trong danh
/// sách để đổi lại.
pub(crate) fn add(
    app: &App,
    workspace: &str,
    info: &TokenInfo,
    token: &Token,
) -> Result<TokenView, ApiError> {
    let now = s1post_local::now();
    let account = token.account();
    // Những kiểu này luôn ra token của cùng một người, nên cái mới thay cái cũ.
    let is_same_person = match &info.origin {
        TokenOrigin::OAuth { grant, .. } => !grant.needs_person(),
        TokenOrigin::Request(_) | TokenOrigin::AwsSso { .. } => true,
    };
    let rows = app.db().tokens(workspace)?;
    let same = rows.into_iter().filter(|row| row.config == info.key);
    let mut replaced = None;
    for old in same.map(TokenView::from) {
        let is_dead = !old.facts.can_refresh && old.facts.expires_at.is_some_and(|at| at <= now);
        let is_theirs = old.facts.account.is_some() && old.facts.account == account;
        if is_same_person || is_dead || is_theirs {
            if replaced.is_none() {
                replaced = Some(old.id);
            } else {
                app.db().remove_token(workspace, &old.id)?;
            }
        }
    }
    put(app, workspace, replaced, info, token)
}

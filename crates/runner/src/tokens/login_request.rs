//! Kiểu xác thực "Lấy từ request đăng nhập": gửi một request đã lưu, lấy giá trị trong response của nó rồi
//! gắn vào request đang gửi.

use std::{fmt, sync::Arc};

use async_trait::async_trait;
use jsonpath_rust::JsonPath;
use s1post_core::{Auth, Exchange, Scope, value_to_text};
use s1post_oauth::{Token, fingerprint};
use serde_json::{Value, json};

use super::{TokenInfo, TokenOrigin, moment};
use crate::event::ItemReport;

pub const KIND: &str = "loginRequest";

/// Request nằm ngoài collection đang chạy. Dòng lệnh chỉ có một collection nên không cần.
#[async_trait]
pub trait SavedRequests: Send + Sync + fmt::Debug {
    /// Chạy request này và chờ kết quả. `chain` là ID các request đăng nhập đang dở, để chúng không chờ
    /// lẫn nhau mãi.
    async fn run(&self, id: &str, chain: Vec<String>) -> Result<Arc<ItemReport>, String>;
}

pub(crate) struct LoginRequest {
    pub request: String,
    from: From,
    /// JSONPath, tên header hoặc tên cookie.
    path: String,
    life: Life,
    target: Target,
}

enum From {
    Body,
    Header,
    Cookie,
}

enum Life {
    /// Dùng tới khi server trả 401.
    Unknown,
    /// Mili giây.
    Fixed(i64),
    /// JSONPath tới ô ghi hạn dùng.
    Field(String),
}

enum Target {
    Header { name: String, prefix: String },
    Query(String),
}

impl TokenInfo {
    /// Token mà `auth` kiểu lấy từ request đăng nhập sẽ dùng.
    pub fn of_login(auth: &Auth, name: &str, environment: &Scope) -> Result<Self, String> {
        Ok(LoginRequest::read(auth)?.info(name, environment))
    }
}

impl LoginRequest {
    pub fn read(auth: &Auth) -> Result<Self, String> {
        let text = |name: &str| {
            let text = auth.text(name)?.trim().to_owned();
            Some(text).filter(|text| !text.is_empty())
        };
        let request = text("request").ok_or("chưa chọn request đăng nhập")?;
        let (from, missing) = match text("source").as_deref() {
            Some("header") => (From::Header, "chưa ghi tên header chứa token"),
            Some("cookie") => (From::Cookie, "chưa ghi tên cookie chứa token"),
            _ => (From::Body, "chưa chọn chỗ lấy token trong response"),
        };
        let path = text("path").ok_or(missing)?;
        let life = match text("lifetime").as_deref() {
            Some("minutes") => {
                let minutes: f64 = text("minutes")
                    .and_then(|text| text.replace(',', ".").parse().ok())
                    .filter(|minutes: &f64| *minutes > 0.0)
                    .ok_or("số phút dùng token phải lớn hơn 0")?;
                Life::Fixed((minutes * 60_000.0) as i64)
            }
            Some("field") => {
                Life::Field(text("expiresPath").ok_or("chưa chọn ô ghi hạn dùng của token")?)
            }
            _ => Life::Unknown,
        };
        let target = if text("addTokenTo").as_deref() == Some("queryParams") {
            Target::Query(text("queryName").unwrap_or_else(|| "access_token".into()))
        } else {
            Target::Header {
                name: text("headerName").unwrap_or_else(|| "Authorization".into()),
                // Người dùng xóa trống là muốn gửi đúng giá trị, không kèm chữ nào.
                prefix: auth
                    .text("headerPrefix")
                    .unwrap_or_else(|| "Bearer".into())
                    .trim()
                    .to_owned(),
            }
        };
        Ok(Self {
            request,
            from,
            path,
            life,
            target,
        })
    }

    /// Cùng request đăng nhập nhưng khác môi trường là khác tài khoản.
    pub fn info(&self, name: &str, environment: &Scope) -> TokenInfo {
        let environment = environment.id.as_ref().or(environment.name.as_ref());
        let from = match self.from {
            From::Body => "body",
            From::Header => "header",
            From::Cookie => "cookie",
        };
        TokenInfo {
            key: fingerprint(&json!([KIND, self.request, environment, from, self.path])),
            name: name.to_owned(),
            origin: TokenOrigin::Request(self.request.clone()),
            config: None,
            portal: None,
        }
    }

    /// Tìm token trong response của request đăng nhập.
    pub fn extract(&self, exchange: &Exchange) -> Result<Token, String> {
        let response = exchange.response();
        if response.status >= 400 {
            return Err(format!("server trả mã {}", response.status));
        }
        let now = moment::now();
        let body = || {
            serde_json::from_slice::<Value>(&response.body)
                .map_err(|_| "response không phải JSON nên không tìm được theo JSONPath".to_owned())
        };
        let value = match self.from {
            From::Body => pick(&body()?, &self.path)?,
            From::Header => response
                .headers
                .get(&self.path)
                .map(|text| text.trim().into()),
            From::Cookie => cookie(exchange, &self.path).map(Value::from),
        };
        let value =
            value.filter(|value| !value.is_null() && !value.is_object() && !value.is_array());
        let access = value
            .map(|value| value_to_text(&value))
            .filter(|text| !text.is_empty());
        let access = access.ok_or_else(|| match self.from {
            From::Body => format!("không thấy giá trị nào ở {} trong response", self.path),
            From::Header => format!("response không có header {}", self.path),
            From::Cookie => format!("response không đặt cookie {}", self.path),
        })?;
        let expires_at = match &self.life {
            Life::Unknown => None,
            Life::Fixed(life) => Some(now.saturating_add(*life)),
            Life::Field(path) => {
                let found = pick(&body()?, path)?;
                let at = found
                    .as_ref()
                    .and_then(|value| moment::deadline(value, now));
                Some(at.ok_or_else(|| format!("không đọc được hạn dùng của token ở {path}"))?)
            }
        };
        Ok(Token {
            access,
            obtained_at: now,
            expires_at,
            ..Token::default()
        })
    }

    /// Kiểu xác thực có sẵn làm đúng việc gắn giá trị này vào request.
    pub fn apply(&self, value: &str) -> Auth {
        match &self.target {
            Target::Query(name) => Auth::new("apikey")
                .with("in", "query")
                .with("key", name.as_str())
                .with("value", value),
            Target::Header { name, prefix } => {
                // Có server trả sẵn cả chữ Bearer.
                let has_prefix = value
                    .split_once(' ')
                    .is_some_and(|(first, _)| first.eq_ignore_ascii_case(prefix));
                let value = if prefix.is_empty() || has_prefix {
                    value.to_owned()
                } else {
                    format!("{prefix} {value}")
                };
                Auth::new("apikey")
                    .with("key", name.as_str())
                    .with("value", value)
            }
        }
    }
}

fn pick(body: &Value, path: &str) -> Result<Option<Value>, String> {
    let found = body
        .query(path)
        .map_err(|_| format!("JSONPath {path} viết sai"))?;
    Ok(found.first().map(|value| (*value).clone()))
}

/// Cookie có thể được đặt ở lượt chuyển hướng chứ không phải lượt cuối.
fn cookie(exchange: &Exchange, name: &str) -> Option<String> {
    let responses = exchange.hops().filter_map(|hop| hop.response.as_ref());
    let set = responses.flat_map(|response| response.headers.get_all("Set-Cookie"));
    let found = set.filter_map(|line| line.split(';').next()?.split_once('='));
    let found = found.filter(|(own, _)| own.trim() == name);
    found.last().map(|(_, value)| value.trim().to_owned())
}

use std::fmt;

use s1post_core::Response;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Jwt, OAuthError, ProviderError, Registration, form, jwt::seconds};

/// Token vừa nhận hoặc đang cất. Thời điểm tính bằng mili giây từ 1970.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Token {
    pub access: String,
    pub id: Option<String>,
    pub refresh: Option<String>,
    /// `token_type` server ghi, thường là `Bearer`.
    pub kind: Option<String>,
    /// Trống khi server không nói, tức là đúng scope đã xin.
    pub scope: Option<String>,
    pub obtained_at: i64,
    /// `None` là không rõ.
    pub expires_at: Option<i64>,
    /// Chỉ có ở phiên đăng nhập AWS.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registration: Option<Box<Registration>>,
    /// Chỗ của token trong kho, do nơi cất đặt khi đọc ra. Làm mới xong thì ghi về đúng chỗ này, dù trong
    /// lúc chờ người dùng đã đổi sang tài khoản khác.
    #[serde(skip)]
    pub place: Option<String>,
}

impl Token {
    /// Đọc câu trả lời của bước lấy token. Có server trả lỗi kèm mã 200, và có server trả dạng form
    /// dù được xin JSON.
    pub fn read(response: &Response, now: i64) -> Result<Self, OAuthError> {
        let fields = fields(response)?;
        let token = Self::from_fields(&fields, now);
        if token.access.is_empty() && token.id.is_none() {
            let names: Vec<_> = fields.keys().take(8).map(String::as_str).collect();
            let names = match names.as_slice() {
                [] => "câu trả lời trống".to_owned(),
                names => format!("chỉ có {}", names.join(", ")),
            };
            return Err(OAuthError::BadAnswer(format!(
                "server trả mã {} nhưng không có access_token ({names}). \
                 Kiểm tra lại địa chỉ lấy token",
                response.status
            )));
        }
        Ok(token)
    }

    pub(crate) fn from_fields(fields: &Map<String, Value>, now: i64) -> Self {
        let text = |name: &str| match fields.get(name)? {
            Value::String(text) => Some(text.clone()).filter(|text| !text.is_empty()),
            _ => None,
        };
        let access = text("access_token").unwrap_or_default();
        let lifetime = fields.get("expires_in").and_then(seconds);
        let expires_at = lifetime
            .map(|seconds| now.saturating_add(seconds.saturating_mul(1000)))
            .or_else(|| Jwt::decode(&access)?.expires_at());
        Self {
            id: text("id_token"),
            refresh: text("refresh_token"),
            kind: text("token_type"),
            scope: text("scope"),
            obtained_at: now,
            expires_at,
            registration: None,
            place: None,
            access,
        }
    }

    /// Giá trị sẽ gửi đi.
    pub fn value(&self, uses_id: bool) -> Option<&str> {
        let value = if uses_id {
            self.id.as_deref()
        } else {
            Some(&*self.access)
        };
        value.filter(|value| !value.is_empty())
    }

    /// Hạn của giá trị sẽ gửi đi. ID token có hạn riêng.
    pub fn expiry(&self, uses_id: bool) -> Option<i64> {
        match self.id.as_deref().filter(|_| uses_id) {
            Some(id) => Jwt::decode(id)?.expires_at(),
            None => self.expires_at,
        }
    }

    pub fn is_fresh(&self, uses_id: bool, now: i64) -> bool {
        self.expiry(uses_id).is_none_or(|at| at > now)
    }

    /// Ghép kết quả làm mới vào token cũ: server không gửi lại phần nào thì phần đó giữ nguyên.
    pub fn renewed(&self, new: Self) -> Self {
        Self {
            id: new.id.or_else(|| self.id.clone()),
            refresh: new.refresh.or_else(|| self.refresh.clone()),
            kind: new.kind.or_else(|| self.kind.clone()),
            scope: new.scope.or_else(|| self.scope.clone()),
            registration: new.registration.or_else(|| self.registration.clone()),
            place: self.place.clone(),
            ..new
        }
    }

    /// Tên tài khoản, đọc từ ID token rồi tới access token.
    pub fn account(&self) -> Option<String> {
        let of = |token: &str| Some(Jwt::decode(token)?.account()?.to_owned());
        self.id.as_deref().and_then(of).or_else(|| of(&self.access))
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Token")
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

/// Các ô trong câu trả lời, hoặc lỗi mà nhà cung cấp báo.
pub(crate) fn fields(response: &Response) -> Result<Map<String, Value>, OAuthError> {
    let text = String::from_utf8_lossy(&response.body);
    let fields = match serde_json::from_str(&text) {
        Ok(Value::Object(map)) => map,
        _ if is_form(response, &text) => form::decode(&text)
            .into_iter()
            .map(|(name, value)| (name, Value::String(value)))
            .collect(),
        _ => Map::new(),
    };
    if let Some(error) = provider_error(&fields) {
        return Err(OAuthError::Provider(error));
    }
    if (200..300).contains(&response.status) && !fields.is_empty() {
        return Ok(fields);
    }
    Err(OAuthError::BadAnswer(unreadable(response, &text)))
}

fn is_form(response: &Response, text: &str) -> bool {
    let kind = response.headers.get("Content-Type").unwrap_or_default();
    // GitHub ghi text/plain hoặc bỏ trống kiểu ở vài đường cũ.
    kind.contains("x-www-form-urlencoded")
        || !text.contains(['<', '\n', ' '])
            && (text.contains("access_token=") || text.contains("error="))
}

/// `error` thường là chữ, nhưng có nơi để cả một object.
pub(crate) fn provider_error(fields: &Map<String, Value>) -> Option<ProviderError> {
    let text = |value: Option<&Value>| value.and_then(Value::as_str).map(str::to_owned);
    let error = fields.get("error").filter(|value| !value.is_null())?;
    let own = text(fields.get("error_description")).or_else(|| text(fields.get("message")));
    let (code, description) = match error {
        Value::Object(inner) => (
            text(inner.get("code"))
                .or_else(|| text(inner.get("status")))
                .unwrap_or_else(|| "không rõ".into()),
            text(inner.get("message")).or(own),
        ),
        Value::String(code) if !code.is_empty() => (code.clone(), own.filter(|text| text != code)),
        _ => return None,
    };
    Some(ProviderError {
        code: shorten(&code, 80),
        description: description.map(|text| shorten(&text, 400)),
    })
}

/// Lỗi hiện ngay trong khung sửa request, còn nguyên văn thì đã có trong console.
fn shorten(text: &str, most: usize) -> String {
    let mut chars = text.chars();
    let short: String = chars.by_ref().take(most).collect();
    if chars.next().is_none() {
        short
    } else {
        format!("{short}…")
    }
}

fn unreadable(response: &Response, text: &str) -> String {
    let is_page = text.trim_start().to_ascii_lowercase().starts_with(['<']);
    let what = match text.trim() {
        "" => "body trống".to_owned(),
        _ if is_page => "body là một trang web, không phải JSON".to_owned(),
        text => format!("body là: {}", shorten(text, 160)),
    };
    let status = response.status;
    match status {
        404 | 405 => {
            format!("server trả mã {status}, {what}. Địa chỉ này có vẻ không phải nơi lấy token")
        }
        300..400 => {
            format!("server chuyển sang trang khác (mã {status}). Kiểm tra lại địa chỉ lấy token")
        }
        _ => format!("server trả mã {status}, {what}"),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use s1post_core::{Headers, HttpVersion};
    use serde_json::json;

    use super::*;
    use crate::jwt::tests::jwt;

    pub fn response(status: u16, kind: &str, body: &str) -> Response {
        let mut headers = Headers::new();
        headers.push("Content-Type", kind);
        Response {
            status,
            reason: String::new(),
            version: HttpVersion::Http11,
            headers,
            trailers: Headers::new(),
            body: body.to_owned().into(),
            header_bytes: 0,
            body_bytes: 0,
            decode_error: None,
        }
    }

    fn read(status: u16, body: Value) -> Result<Token, OAuthError> {
        Token::read(
            &response(status, "application/json", &body.to_string()),
            1000,
        )
    }

    #[test]
    fn lifetime_comes_from_the_answer_then_from_the_token() {
        let expiry = |body: Value| read(200, body).unwrap().expires_at;
        assert_eq!(
            expiry(json!({ "access_token": "a", "expires_in": 60 })),
            Some(61_000)
        );
        assert_eq!(
            expiry(json!({ "access_token": "a", "expires_in": "60" })),
            Some(61_000)
        );
        assert_eq!(
            expiry(json!({ "access_token": jwt(json!({ "exp": 9 })) })),
            Some(9000)
        );
        assert_eq!(
            expiry(json!({ "access_token": "a", "expires_in": null })),
            None
        );
        assert_eq!(
            expiry(json!({ "access_token": "a", "expires_in": 1e300 })),
            Some(i64::MAX)
        );
    }

    #[test]
    fn an_id_token_has_its_own_lifetime() {
        let id = jwt(json!({ "exp": 5, "email": "a@b.vn" }));
        let token = read(
            200,
            json!({ "access_token": "a", "id_token": id, "expires_in": 60 }),
        )
        .unwrap();
        assert_eq!(token.expiry(true), Some(5000));
        assert_eq!(token.value(true), Some(&*id));
        assert!(token.is_fresh(false, 60_000) && !token.is_fresh(true, 60_000));
        assert_eq!(token.account().as_deref(), Some("a@b.vn"));
        assert_eq!(Token::default().value(true), None);
    }

    #[test]
    fn reads_a_form_answer() {
        let body = "access_token=gho%2Bx&scope=repo%2Cuser&token_type=bearer";
        for kind in [
            "application/x-www-form-urlencoded; charset=utf-8",
            "text/plain",
        ] {
            let token = Token::read(&response(200, kind, body), 0).unwrap();
            assert_eq!(token.access, "gho+x");
            assert_eq!(token.scope.as_deref(), Some("repo,user"));
        }
    }

    #[test]
    fn an_error_is_an_error_even_with_status_200() {
        let error = read(
            200,
            json!({ "error": "invalid_client", "error_description": "Sai khóa." }),
        );
        let text = error.unwrap_err().to_string();
        assert!(
            text.starts_with("nhà cung cấp trả lỗi invalid_client: Sai khóa. Client ID"),
            "{text}"
        );
        let odd = read(
            400,
            json!({ "error": { "code": 7, "status": "DENIED", "message": "không" } }),
        );
        assert_eq!(
            odd.unwrap_err().to_string(),
            "nhà cung cấp trả lỗi DENIED: không"
        );
        let own = read(400, json!({ "error": "ma_rieng" }))
            .unwrap_err()
            .to_string();
        assert_eq!(own, "nhà cung cấp trả lỗi ma_rieng");
    }

    #[test]
    fn a_very_long_error_is_cut() {
        let long = json!({ "error": "ấ".repeat(5000), "error_description": "ế".repeat(5000) });
        let text = read(400, long).unwrap_err().to_string();
        assert!(text.chars().count() < 600, "{text}");
        assert!(text.ends_with('…'), "{text}");
    }

    #[test]
    fn says_what_came_back_instead_of_a_token() {
        let page = Token::read(&response(404, "text/html", "<!doctype html>…"), 0).unwrap_err();
        assert!(
            page.to_string().contains("404, body là một trang web"),
            "{page}"
        );
        let empty = Token::read(&response(200, "", ""), 0).unwrap_err();
        assert_eq!(empty.to_string(), "server trả mã 200, body trống");
        let other = read(200, json!({ "token": "x" })).unwrap_err();
        assert!(other.to_string().contains("chỉ có token"), "{other}");
    }

    #[test]
    fn a_rotated_refresh_token_replaces_the_old_one() {
        let old = read(
            200,
            json!({ "access_token": "a", "refresh_token": "r1", "scope": "x" }),
        )
        .unwrap();
        let kept = old.renewed(read(200, json!({ "access_token": "b" })).unwrap());
        assert_eq!((&*kept.access, kept.refresh.as_deref()), ("b", Some("r1")));
        assert_eq!(kept.scope.as_deref(), Some("x"));
        let rotated =
            old.renewed(read(200, json!({ "access_token": "c", "refresh_token": "r2" })).unwrap());
        assert_eq!(rotated.refresh.as_deref(), Some("r2"));
    }
}

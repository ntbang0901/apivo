use std::collections::HashSet;

use s1post_core::{Auth, value_to_text};
use s1post_exchange::snippet::{Login, Target};
use s1post_model::{Param, RequestDef, substitute};
use s1post_oauth::KIND as OAUTH2;
use s1post_runner::{LOGIN_REQUEST, MASK, aws_profile_of};

use super::{SnippetNote, marks::Marks};

/// Những tham số mà lộ ra là người khác đăng nhập được.
const SECRETS: [&str; 16] = [
    "password",
    "value",
    "token",
    "accessToken",
    "refreshToken",
    "clientSecret",
    "consumerSecret",
    "tokenSecret",
    "privateKey",
    "passphrase",
    "secret",
    "accessKey",
    "secretKey",
    "sessionToken",
    "authKey",
    "clientToken",
];

/// Những kiểu engine tự tính được header từ bí mật, kèm chữ đứng đầu header đó.
const COMPUTED: [(&str, &str); 7] = [
    ("basic", "Basic"),
    ("hawk", "Hawk"),
    ("oauth1", "OAuth"),
    ("awsv4", "AWS4-HMAC-SHA256"),
    ("jwt", "Bearer"),
    ("asap", "Bearer"),
    ("edgegrid", "EG1-HMAC-SHA256"),
];

/// Che các tham số bí mật gõ thẳng, và thêm vào `names` tên các biến nằm trong tham số bí mật.
pub(super) fn hide(auth: &mut Auth, marks: &mut Marks, names: &mut HashSet<String>) {
    for (name, value) in &mut auth.params {
        if !SECRETS.contains(&name.as_str()) {
            continue;
        }
        let text = value_to_text(value);
        let mut found = vec![];
        substitute(&text, &|_: &str| None, &mut found);
        names.extend(found);
        *value = hide_words(&text, marks).into();
    }
}

/// Phần chữ nằm ngoài các `{{biến}}` thì che, trừ khi chỉ toàn dấu câu.
fn hide_words(text: &str, marks: &mut Marks) -> String {
    let mut out = String::new();
    let mut hide = |words: &str| {
        if words.contains(char::is_alphanumeric) {
            marks.mask()
        } else {
            words.to_owned()
        }
    };
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let Some(len) = rest[start..].find("}}") else {
            break;
        };
        // Biến lồng nhau có nhiều dấu đóng liền nhau.
        let mut end = start + len + 2;
        while rest[start..end].matches("{{").count() > rest[start..end].matches("}}").count() {
            let Some(more) = rest[end..].find("}}") else {
                break;
            };
            end += more + 2;
        }
        out += &hide(&rest[..start]);
        out += &rest[start..end];
        rest = &rest[end..];
    }
    out += &hide(rest);
    out
}

/// Quyết định ai lo phần xác thực: chính thư viện, engine, hay không ai cả vì bí mật đang bị giấu.
/// Trong trường hợp cuối, `def` nhận một header có hình dạng đúng nhưng giá trị bị che.
pub(super) fn settle(
    def: &mut RequestDef,
    target: &Target,
    marks: &mut Marks,
    hides: bool,
) -> (Option<Login>, Option<SnippetNote>) {
    from_url(def, marks, hides);
    let Some(auth) = &def.auth else {
        return (None, None);
    };
    if let Some(place) = token_place(auth) {
        let login = auth.kind.clone();
        def.auth = None;
        match place {
            TokenPlace::Query(name) => def.url.query.push(param(&name, MASK.to_owned())),
            TokenPlace::Header(name, prefix) => {
                let is_same = |header: &Param| header.key.trim().eq_ignore_ascii_case(&name);
                def.headers.retain(|header| !is_same(header));
                let value = format!("{prefix} {MASK}");
                def.headers.push(param(&name, value.trim().to_owned()));
            }
        }
        return (None, Some(SnippetNote::LoginFetched { login }));
    }
    let is_from_profile = aws_profile_of(auth).is_some();
    let params = auth.params.iter().filter(|(_, value)| !value.is_null());
    let login = Login {
        kind: auth.kind.clone(),
        params: params
            .map(|(name, value)| (name.clone(), value_to_text(value)))
            .collect(),
    };
    let kind = login.kind.clone();
    if is_from_profile {
        // Khóa nằm trên máy này, không nằm trong request, nên không mã nào ký được.
        stand_in(def, &login, "AWS4-HMAC-SHA256");
        return (None, Some(SnippetNote::LoginFetched { login: kind }));
    }
    if target.logs_in(&login) {
        def.auth = None;
        // Engine cũng để phần xác thực thắng header tự gõ.
        def.headers.retain(|header| !is_authorization(header));
        return (Some(login), None);
    }
    if matches!(kind.as_str(), "digest" | "ntlm") {
        def.auth = None;
        return (None, Some(SnippetNote::LoginUnsupported { login: kind }));
    }
    let Some((_, scheme)) = COMPUTED.iter().find(|(name, _)| *name == kind) else {
        return (None, None);
    };
    let mut values = login.params.iter().map(|(_, value)| value);
    if !values.clone().any(|value| marks.is_in(value)) {
        let expires = kind != "basic";
        return (
            None,
            expires.then_some(SnippetNote::LoginExpires { login: kind }),
        );
    }
    let hidden = values.any(|value| marks.hides_in(value));
    stand_in(def, &login, scheme);
    let note = if hidden {
        SnippetNote::LoginMasked { login: kind }
    } else {
        SnippetNote::LoginUnfilled { login: kind }
    };
    (None, Some(note))
}

/// Tên và mật khẩu viết trong URL cũng là xác thực kiểu Basic, trừ khi đã có cách khác.
fn from_url(def: &mut RequestDef, marks: &mut Marks, hides: bool) {
    let Some(pair) = def.url.auth.take().filter(|pair| !pair.is_empty()) else {
        return;
    };
    let kind = def.auth.as_ref().map_or("", |auth| auth.kind.as_str());
    if !matches!(kind, "" | "noauth") || def.headers.iter().any(is_authorization) {
        return;
    }
    let login = Login::from_url(&pair);
    let mut password = login.get("password").to_owned();
    if hides && !password.is_empty() && !marks.is_in(&password) {
        password = marks.mask();
    }
    let auth = Auth::new("basic").with("username", login.get("username"));
    def.auth = Some(auth.with("password", password));
}

fn is_authorization(header: &Param) -> bool {
    !header.disabled && header.key.trim().eq_ignore_ascii_case("authorization")
}

fn param(key: &str, value: String) -> Param {
    Param {
        key: key.to_owned(),
        value: Some(value),
        ..Param::default()
    }
}

/// Token sẽ nằm ở đâu trong request.
enum TokenPlace {
    /// Tên header và chữ đứng trước token.
    Header(String, String),
    Query(String),
}

/// `None` khi kiểu này không phải đi lấy token, hoặc token đã dán sẵn.
fn token_place(auth: &Auth) -> Option<TokenPlace> {
    let text = |name: &str| auth.text(name).filter(|text| !text.trim().is_empty());
    let or = |name: &str, usual: &str| text(name).unwrap_or_else(|| usual.to_owned());
    let (header, query) = match auth.kind.as_str() {
        LOGIN_REQUEST => (
            or("headerName", "Authorization"),
            or("queryName", "access_token"),
        ),
        OAUTH2 if text("grant_type").is_some() && text("accessToken").is_none() => {
            ("Authorization".to_owned(), "access_token".to_owned())
        }
        _ => return None,
    };
    if text("addTokenTo").as_deref() == Some("queryParams") {
        return Some(TokenPlace::Query(query));
    }
    let prefix = auth.text("headerPrefix");
    Some(TokenPlace::Header(
        header,
        prefix.unwrap_or_else(|| "Bearer".into()),
    ))
}

fn stand_in(def: &mut RequestDef, login: &Login, scheme: &str) {
    def.auth = None;
    let in_url = match login.kind.as_str() {
        "awsv4" if login.get("addAuthDataToQuery") == "true" => Some("X-Amz-Signature"),
        "oauth1" if login.get("addParamsToHeader") == "false" => Some("oauth_signature"),
        "jwt" if login.get("addTokenTo") == "queryParam" => Some(
            Some(login.get("queryParamKey"))
                .filter(|key| !key.is_empty())
                .unwrap_or("token"),
        ),
        _ => None,
    };
    if let Some(key) = in_url {
        def.url.query.push(param(key, MASK.to_owned()));
        return;
    }
    let scheme = match login.get("headerPrefix").trim() {
        "" => scheme,
        own => own,
    };
    def.headers.retain(|header| !is_authorization(header));
    def.headers
        .push(param("Authorization", format!("{scheme} {MASK}")));
}

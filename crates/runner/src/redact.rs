mod fields;

use std::{
    borrow::Cow,
    collections::{BTreeSet, HashSet},
};

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use s1post_core::{Auth, Scopes, value_to_text};
use s1post_model::{Collection, Node};
use serde_json::Value;

use crate::variables;
use fields::{names_secret, opens_a_url, worth_hiding};

pub const MASK: &str = "****";

/// Giá trị ngắn hơn thế này trùng với chữ thường quá nhiều, che đi thì không đọc được báo cáo nữa.
const SHORTEST: usize = 4;

const SENSITIVE_HEADERS: [&str; 5] = [
    "authorization",
    "proxy-authorization",
    "cookie",
    "set-cookie",
    "x-amz-security-token",
];
const SENSITIVE_WORDS: [&str; 6] = [
    "token", "secret", "password", "api-key", "apikey", "api_key",
];

/// Thêm cho tên biến môi trường, vốn hay viết tắt.
const ENV_WORDS: [&str; 4] = ["key", "pass", "pwd", "credential"];

/// Che giá trị bí mật trước khi in ra màn hình hay ghi vào báo cáo.
///
/// Bí mật là biến có kiểu `secret`, cộng những giá trị thêm bằng [`Redactor::hide`].
#[derive(Clone, Debug, Default)]
pub struct Redactor {
    /// Dài đứng trước, để bí mật này chứa bí mật kia thì vẫn che hết.
    secrets: Vec<String>,
    /// Các biến mà collection dùng để đăng nhập.
    logins: HashSet<String>,
    off: bool,
}

impl Redactor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Không che gì cả, kể cả header đăng nhập.
    pub fn off() -> Self {
        Self {
            off: true,
            ..Self::default()
        }
    }

    /// Nhớ giá trị của các biến bí mật. Gọi lại sau mỗi request vì script có thể đổi chúng.
    ///
    /// Biến thường cũng tính nếu tên của nó cho thấy đó là bí mật, vì ít người đổi kiểu của biến.
    pub fn learn(&mut self, scopes: &Scopes) {
        let all = [
            &scopes.local,
            &scopes.data,
            &scopes.environment,
            &scopes.collection,
            &scopes.globals,
        ];
        let known = all.into_iter().flat_map(|scope| &scope.values);
        for variable in known.filter(|variable| !variable.value.is_null()) {
            let value = variables::text(&variable.value);
            let declared = variable.kind.as_deref() == Some("secret");
            let sounds_so = names_secret(&variable.key) || self.logins.contains(&variable.key);
            if declared || sounds_so && is_hard_to_guess(&value) {
                self.hide(&value);
            }
        }
    }

    pub fn hide(&mut self, secret: &str) {
        if self.off
            || secret.chars().count() < SHORTEST
            || self.secrets.iter().any(|known| known == secret)
        {
            return;
        }
        // Bí mật hiện trong URL ở dạng mã hóa, trong JSON ở dạng có dấu gạch chéo.
        let quoted = Value::from(secret).to_string();
        let forms = [
            secret.to_owned(),
            utf8_percent_encode(secret, NON_ALPHANUMERIC).to_string(),
            url::form_urlencoded::byte_serialize(secret.as_bytes()).collect(),
            quoted[1..quoted.len() - 1].to_owned(),
        ];
        let mut all: BTreeSet<String> = self.secrets.drain(..).collect();
        all.extend(forms);
        self.secrets = all.into_iter().collect();
        self.secrets
            .sort_by_key(|secret| std::cmp::Reverse(secret.len()));
    }

    /// Nhớ giá trị nếu tên của nó cho thấy đó là bí mật, dành cho biến trong file `.env`.
    pub fn hide_named(&mut self, name: &str, value: &str) {
        if sounds_secret(name) {
            self.hide(value);
        }
    }

    /// Giá trị của một tham số đăng nhập để in ra, che khi tên của nó cho thấy đó là bí mật.
    pub fn named(&self, name: &str, value: &str) -> String {
        if !self.off && sounds_secret(name) {
            MASK.to_owned()
        } else {
            self.text(value).into_owned()
        }
    }

    pub fn text<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let mut text = Cow::Borrowed(text);
        for secret in &self.secrets {
            if text.contains(secret.as_str()) {
                text = Cow::Owned(text.replace(secret.as_str(), MASK));
            }
        }
        text
    }

    /// Giá trị header để in ra. Header đăng nhập bị che cả khi giá trị không phải biến bí mật.
    pub fn header(&self, name: &str, value: &str) -> String {
        if self.off || !is_sensitive(name) {
            return if is_url_header(name) {
                self.url(value)
            } else {
                self.text(value).into_owned()
            };
        }
        // Giữ chữ đầu như "Bearer" để còn biết đang dùng kiểu nào.
        match value.split_once(' ') {
            Some((scheme, _)) if name.to_ascii_lowercase().ends_with("authorization") => {
                format!("{scheme} {MASK}")
            }
            _ => MASK.to_owned(),
        }
    }

    /// Giá trị của một ô có tên: tham số trong URL, ô của form, biến.
    pub fn field(&self, name: &str, value: &str) -> String {
        if !self.off && opens_a_url(name) && worth_hiding(value) {
            MASK.to_owned()
        } else {
            self.text(value).into_owned()
        }
    }

    /// URL để in ra. Tham số có tên như `api_key` bị che cả khi giá trị không phải biến bí mật.
    pub fn url(&self, url: &str) -> String {
        let url = self.text(url);
        if self.off {
            return url.into_owned();
        }
        let spots = fields::in_url(&url);
        fields::replace(url, spots)
    }

    /// Body hoặc chữ tự do để in ra. Hiểu JSON, form và multipart.
    pub fn body(&self, text: &str) -> String {
        let text = self.text(text);
        if self.off {
            return text.into_owned();
        }
        let spots = if fields::is_multipart(&text) {
            fields::in_multipart(&text)
        } else if text.contains(|c: char| c == '"' || c.is_whitespace()) {
            fields::in_json(&text)
        } else {
            fields::in_pairs(&text)
        };
        fields::replace(text, spots)
    }

    /// Nhớ những gì collection dùng để đăng nhập: giá trị viết thẳng, và tên biến chứa giá trị đó.
    pub fn learn_logins(&mut self, collection: &Collection) {
        let mut auths: Vec<&Auth> = collection.auth.iter().collect();
        let mut nodes: Vec<&Node> = collection.nodes.iter().collect();
        while let Some(node) = nodes.pop() {
            match node {
                Node::Folder(folder) => {
                    auths.extend(&folder.auth);
                    nodes.extend(&folder.nodes);
                }
                Node::Item(item) => auths.extend(&item.request.auth),
            }
        }
        for auth in auths {
            for (name, value) in &auth.params {
                let is_secret = match auth.kind.as_str() {
                    "apikey" => name == "value",
                    _ => names_secret(name),
                };
                if !is_secret {
                    continue;
                }
                let value = value_to_text(value);
                let variables = value.split("{{").skip(1);
                let names = variables.filter_map(|rest| Some(rest.split_once("}}")?.0.to_owned()));
                self.logins.extend(names);
                if worth_hiding(&value) && is_hard_to_guess(&value) {
                    self.hide(&value);
                }
            }
        }
    }

    pub fn value(&self, value: &Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.text(text).into_owned()),
            Value::Array(items) => items.iter().map(|item| self.value(item)).collect(),
            Value::Object(fields) => fields
                .iter()
                .map(|(key, value)| (self.text(key).into_owned(), self.value(value)))
                .collect(),
            other => other.clone(),
        }
    }
}

/// Mật khẩu là một từ thông thường thì không che khắp nơi, vì từ đó còn xuất hiện ở nhiều chỗ khác.
fn is_hard_to_guess(value: &str) -> bool {
    value.chars().count() >= 8 && value.contains(|c: char| c.is_ascii_digit())
}

fn is_url_header(name: &str) -> bool {
    ["location", "content-location", "referer"].contains(&name.to_ascii_lowercase().as_str())
}

fn sounds_secret(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    is_sensitive(name) || ENV_WORDS.iter().any(|word| lower.contains(word))
}

fn is_sensitive(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    SENSITIVE_HEADERS.contains(&name.as_str())
        || SENSITIVE_WORDS.iter().any(|word| name.contains(word))
}

#[cfg(test)]
mod tests {
    use s1post_core::Variable;
    use serde_json::json;

    use super::*;

    fn knowing(secrets: &[&str]) -> Redactor {
        let mut redactor = Redactor::new();
        secrets.iter().for_each(|secret| redactor.hide(secret));
        redactor
    }

    #[test]
    fn learns_only_secret_variables() {
        let mut scopes = Scopes::default();
        let mut secret = Variable::new("token", "s3cr3t");
        secret.kind = Some("secret".to_owned());
        scopes.environment.values = vec![secret, Variable::new("user", "nguyen")];
        let mut redactor = Redactor::new();
        redactor.learn(&scopes);
        assert_eq!(redactor.text("nguyen s3cr3t s3cr3t"), "nguyen **** ****");
    }

    #[test]
    fn secret_variables_are_hidden_the_way_they_are_sent() {
        let secret = |name: &str, value: Value| {
            let mut variable = Variable::new(name, value);
            variable.kind = Some("secret".to_owned());
            variable
        };
        let mut scopes = Scopes::default();
        scopes.environment.values = vec![
            secret("keys", json!(["khóa-1", "khóa-2"])),
            secret("later", Value::Null),
        ];
        let mut redactor = Redactor::new();
        redactor.learn(&scopes);
        assert_eq!(redactor.text("k=khóa-1,khóa-2 v=null"), "k=**** v=null");
    }

    #[test]
    fn hides_encoded_forms_of_a_secret() {
        let redactor = knowing(&["a b+c/\"d\""]);
        for shown in [
            "a b+c/\"d\"",
            "a%20b%2Bc%2F%22d%22",
            "a+b%2Bc%2F%22d%22",
            "a b+c/\\\"d\\\"",
        ] {
            assert_eq!(redactor.text(&format!("<{shown}>")), "<****>", "{shown}");
        }
    }

    #[test]
    fn environment_names_tell_what_is_secret() {
        let mut redactor = Redactor::new();
        for (name, value) in [
            ("DB_PASS", "mật khẩu"),
            ("STRIPE_KEY", "sk_live"),
            ("HOST", "localhost"),
        ] {
            redactor.hide_named(name, value);
        }
        assert_eq!(
            redactor.text("mật khẩu sk_live localhost"),
            "**** **** localhost"
        );
        assert_eq!(redactor.named("accessKey", "AKIA"), MASK);
        assert_eq!(redactor.named("region", "us-east-1"), "us-east-1");
    }

    #[test]
    fn shows_everything_when_off() {
        let mut redactor = Redactor::off();
        redactor.hide("abcdef");
        assert_eq!(redactor.text("abcdef"), "abcdef");
        assert_eq!(redactor.header("Authorization", "Bearer abc"), "Bearer abc");
    }

    #[test]
    fn hides_the_longer_secret_first() {
        assert_eq!(
            knowing(&["abcd", "abcdefgh"]).text("abcdefgh abcd"),
            "**** ****"
        );
    }

    #[test]
    fn leaves_very_short_values_readable() {
        assert_eq!(knowing(&["1", "abc"]).text("1 abc"), "1 abc");
        assert_eq!(knowing(&["mật1"]).text("mật1"), MASK);
    }

    #[test]
    fn masks_login_headers_but_keeps_the_scheme() {
        let redactor = Redactor::new();
        assert_eq!(
            redactor.header("authorization", "Bearer abc"),
            "Bearer ****"
        );
        assert_eq!(redactor.header("Set-Cookie", "sid=1; Path=/"), MASK);
        assert_eq!(redactor.header("X-Api-Key", "k"), MASK);
        assert_eq!(redactor.header("Accept", "*/*"), "*/*");
    }

    #[test]
    fn walks_into_json() {
        let redactor = knowing(&["s3cr3t"]);
        assert_eq!(
            redactor.value(&json!({"a": ["x s3cr3t", 1], "s3cr3t": null})),
            json!({"a": ["x ****", 1], "****": null})
        );
    }

    #[test]
    fn urls_hide_values_by_name() {
        let redactor = Redactor::new();
        for (url, shown) in [
            (
                "https://a.vn/x?api_key=abc&q=1",
                "https://a.vn/x?api_key=****&q=1",
            ),
            (
                "/x?q=1&access_token=a%20b#top",
                "/x?q=1&access_token=****#top",
            ),
            ("/x?user%5Bpassword%5D=a", "/x?user%5Bpassword%5D=****"),
            (
                "https://s3/a?X-Amz-Signature=ab&X-Amz-Date=1",
                "https://s3/a?X-Amz-Signature=****&X-Amz-Date=1",
            ),
            (
                "https://app/#access_token=abc&state=1",
                "https://app/#access_token=****&state=1",
            ),
        ] {
            assert_eq!(redactor.url(url), shown);
        }
        for same in [
            "https://a.vn/token=1/x",
            "/x?token=",
            "/x?token",
            "/x?token={{token}}",
            "/x?token=%7B%7Btoken%7D%7D",
            "/x?next_page_token=abc",
        ] {
            assert_eq!(redactor.url(same), same);
        }
        assert_eq!(redactor.header("Location", "/x?token=abc"), "/x?token=****");
        assert_eq!(Redactor::off().url("/x?token=abc"), "/x?token=abc");
    }

    #[test]
    fn bodies_hide_values_by_name() {
        let redactor = Redactor::new();
        for (body, shown) in [
            (
                r#"{ "user": "an", "password" : "a\"b", "n": [{"accessToken":"x"}] }"#,
                r#"{ "user": "an", "password" : "****", "n": [{"accessToken":"****"}] }"#,
            ),
            (
                r#"{"password": 123456, "ok": true}"#,
                r#"{"password": "****", "ok": true}"#,
            ),
            (
                r#"đã đăng nhập {"token":"abc"}"#,
                r#"đã đăng nhập {"token":"****"}"#,
            ),
            (r#"{"token":"bị cắt giữa chừ"#, r#"{"token":"****""#),
            (
                "grant_type=password&client_secret=abc",
                "grant_type=password&client_secret=****",
            ),
            (
                "--b\r\nContent-Disposition: form-data; name=\"password\"\r\n\r\nab\r\ncd\r\n--b\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n1\r\n--b--\r\n",
                "--b\r\nContent-Disposition: form-data; name=\"password\"\r\n\r\n****\r\n--b\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n1\r\n--b--\r\n",
            ),
        ] {
            assert_eq!(redactor.body(body), shown);
        }
        for same in [
            r#"{"password": "", "token": null, "secret": {"a": 1}}"#,
            r#"{"password": "{{pw}}", "token_type": "bearer"}"#,
            r#"["password", "token"]"#,
            r#"{"a": "password", "b": "x"}"#,
            "mật khẩu là gì? token=abc thì sao",
            r#"{"a": "chưa đóng"#,
            "\"",
            "",
        ] {
            assert_eq!(redactor.body(same), same);
        }
        let shown = Redactor::off().body(r#"{"token":"abc"}"#);
        assert_eq!(shown, r#"{"token":"abc"}"#);
    }

    #[test]
    fn ordinary_variables_are_secret_when_named_so_or_used_to_log_in() {
        let collection = Collection::from_value(&json!({
            "info": {"name": "C"},
            "auth": {"type": "apikey", "apikey": [
                {"key": "key", "value": "X-Mã"}, {"key": "value", "value": "{{mã khách}}"}
            ]},
            "item": [{"name": "F", "auth": {"type": "basic", "basic": [
                {"key": "username", "value": "quản-trị-1"}, {"key": "password", "value": "viết-thẳng-1"}
            ]}, "item": [{"name": "A", "request": {"url": "/", "auth": {"type": "basic", "basic": [
                {"key": "password", "value": "admin"}
            ]}}}]}]
        }))
        .unwrap();
        let mut redactor = Redactor::new();
        redactor.learn_logins(&collection);
        let mut scopes = Scopes::default();
        scopes.environment.values = vec![
            Variable::new("mã khách", "khách-hàng-1"),
            Variable::new("accessToken", "ey.abc.123"),
            Variable::new("password", "password"),
            Variable::new("tên", "nguyễn-văn-1"),
        ];
        redactor.learn(&scopes);
        assert_eq!(
            redactor.text("khách-hàng-1 ey.abc.123 viết-thẳng-1"),
            "**** **** ****"
        );
        // Mật khẩu là một từ thông thường mà che khắp nơi thì không đọc được báo cáo nữa.
        let same = "admin password nguyễn-văn-1 quản-trị-1 X-Mã";
        assert_eq!(redactor.text(same), same);
    }
}

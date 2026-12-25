mod fields;
mod known;
mod learn;
mod names;

use std::{borrow::Cow, collections::HashSet};

use serde_json::{Map, Value};

use fields::{scheme_length, worth_hiding};
use known::Known;

pub const MASK: &str = fields::MASKED;

/// Giá trị ngắn hơn thế này trùng với chữ thường quá nhiều, che đi thì không đọc được báo cáo nữa.
const SHORTEST: usize = 4;

/// Che giá trị bí mật trước khi in ra màn hình hay ghi vào báo cáo.
///
/// Có hai cách nhận ra bí mật: giá trị đã biết thì che ở mọi nơi, còn ô có tên như `password` thì
/// che dù chưa biết giá trị. Che dư còn hơn sót.
#[derive(Clone, Debug, Default)]
pub struct Redactor {
    known: Known,
    /// Các biến mà collection dùng để đăng nhập.
    logins: HashSet<String>,
    /// Tên ô, viết thường, mà collection dùng để gửi khóa đăng nhập.
    names: HashSet<String>,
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

    pub fn is_off(&self) -> bool {
        self.off
    }

    pub fn hide(&mut self, secret: &str) {
        self.known.add(secret);
    }

    /// Nhớ giá trị nếu tên của nó cho thấy đó là bí mật, dành cho biến trong file `.env`.
    pub fn hide_named(&mut self, name: &str, value: &str) {
        if names::is_key(name) {
            self.hide(value);
        } else if let Some((login, _)) = value
            .split_once("://")
            .and_then(|(_, rest)| rest.rsplit_once('@'))
            && let Some((_, password)) = login.split_once(':')
        {
            self.hide(password);
        }
    }

    fn is_secret(&self, name: &str) -> bool {
        names::is_secret(name) || self.names.contains(&name.to_lowercase())
    }

    /// Giá trị của một tham số đăng nhập để in ra, che khi tên của nó cho thấy đó là bí mật.
    pub fn named(&self, name: &str, value: &str) -> String {
        if !self.off && names::is_key(name) && worth_hiding(value) {
            MASK.to_owned()
        } else {
            self.text(value).into_owned()
        }
    }

    /// Chữ bất kỳ để in ra: tên, câu lỗi, dòng console, URL.
    pub fn text<'a>(&self, text: &'a str) -> Cow<'a, str> {
        self.read(text, |_| vec![])
    }

    /// `more` là cách đọc riêng của loại chữ này.
    fn read<'a>(&self, text: &'a str, more: impl FnOnce(&'a str) -> fields::Spots) -> Cow<'a, str> {
        if self.off {
            return Cow::Borrowed(text);
        }
        let mut spots = self.known.spots(text);
        spots.extend(fields::in_text(text, &|name| self.is_secret(name)));
        spots.extend(more(text));
        fields::replace(text, spots)
    }

    /// Giá trị của một ô có tên: header, tham số trong URL, ô của form, biến.
    pub fn field(&self, name: &str, value: &str) -> String {
        if self.off || !self.is_secret(name) {
            return self.text(value).into_owned();
        }
        let (scheme, secret) = value.split_at(scheme_length(value));
        if worth_hiding(secret) {
            format!("{scheme}{MASK}")
        } else {
            self.text(value).into_owned()
        }
    }

    /// Chữ chắc chắn là một URL.
    pub fn url(&self, url: &str) -> String {
        self.read(url, |url| fields::in_url(url, &|name| self.is_secret(name)))
            .into_owned()
    }

    /// Body hoặc chữ tự do để in ra. Hiểu thêm form và multipart.
    pub fn body(&self, text: &str) -> String {
        self.read(text, |text| {
            let is_secret = |name: &str| self.is_secret(name);
            let mut spots = fields::in_form(text, &is_secret);
            spots.extend(fields::in_multipart(text, &is_secret));
            spots
        })
        .into_owned()
    }

    /// Che trong mọi chuỗi. Tên khóa giữ nguyên vì chương trình khác tìm theo tên đó.
    pub fn value(&self, value: Value) -> Value {
        match value {
            Value::String(text) => match self.text(&text) {
                Cow::Borrowed(_) => Value::String(text),
                Cow::Owned(shown) => Value::String(shown),
            },
            Value::Array(items) => items.into_iter().map(|item| self.value(item)).collect(),
            Value::Object(fields) => {
                let shown = fields
                    .into_iter()
                    .map(|(key, value)| (key, self.value(value)));
                Value::Object(shown.collect::<Map<_, _>>())
            }
            Value::Number(number) if !self.off && self.known.is(&number.to_string()) => MASK.into(),
            other => other,
        }
    }

    /// Dữ liệu không đọc được thành chữ có chứa bí mật đã biết không.
    pub fn is_in(&self, bytes: &[u8]) -> bool {
        !self.off && self.known.is_in(bytes)
    }
}

#[cfg(test)]
mod tests {
    use s1post_core::{Auth, Scopes, Variable};
    use s1post_model::Collection;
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
        redactor.hide_named("DATABASE_URL", "postgres://u:mật-khẩu-2@h/db");
        assert_eq!(redactor.text("u mật-khẩu-2"), "u ****");
        assert_eq!(redactor.named("accessKey", "khóa"), MASK);
        assert_eq!(redactor.named("region", "us-east-1"), "us-east-1");
    }

    #[test]
    fn shows_everything_when_off() {
        let mut redactor = Redactor::off();
        redactor.hide("abcdef");
        assert_eq!(redactor.text("abcdef"), "abcdef");
        assert_eq!(redactor.field("Authorization", "Bearer abc"), "Bearer abc");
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
    fn fields_are_masked_by_name_but_keep_the_scheme() {
        let redactor = Redactor::new();
        for (name, value, shown) in [
            ("authorization", "Bearer abc", "Bearer ****"),
            // Chữ đầu lạ thì có thể chính là khóa.
            ("Authorization", "khóa-lạ v1", "****"),
            ("Authorization", "Bearer {{token}}", "Bearer {{token}}"),
            ("Set-Cookie", "sid=1; Path=/", "****"),
            ("X-Api-Key", "k", "****"),
            ("Accept", "*/*", "*/*"),
            (
                "Location",
                "http://an:pw@h/x?token=abc",
                "http://an:****@h/x?token=****",
            ),
        ] {
            assert_eq!(redactor.field(name, value), shown);
        }
    }

    #[test]
    fn walks_into_json() {
        let redactor = knowing(&["s3cr3t"]);
        let mut redactor = redactor;
        redactor.hide("48213377");
        // Tên khóa giữ nguyên: chương trình đọc báo cáo tìm theo tên đó.
        assert_eq!(
            redactor.value(json!({"a": ["x s3cr3t", 1, 48213377], "s3cr3t": null})),
            json!({"a": ["x ****", 1, "****"], "s3cr3t": null})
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
            ("https://an:pw@a.vn/x", "https://an:****@a.vn/x"),
            ("https://a1b2c3d4e5@a.vn/x", "https://****@a.vn/x"),
            ("/x?token=a, b;c&q=1", "/x?token=****&q=1"),
        ] {
            assert_eq!(redactor.url(url), shown);
        }
        for same in [
            "/x?token=",
            "/x?token",
            "/x?token={{token}}",
            "/x?token=%7B%7Btoken%7D%7D",
            "/x?next_page_token=abc",
            "https://an@a.vn/x",
            "https://a.vn/@an:x",
        ] {
            assert_eq!(redactor.url(same), same);
        }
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
            (r#"{"token":"bị cắt giữa chừ"#, r#"{"token":"****"#),
            (
                r#"{"token": null, "secret": {"a": "x", "b": ["y", 123456, 7]}, "c": "z"}"#,
                r#"{"token": null, "secret": {"a": "****", "b": ["****", "****", 7]}, "c": "z"}"#,
            ),
            (
                r#"{"payload":"{\"password\":\"a\\\"b\",\"n\":1,\"pin\":1234}"}"#,
                r#"{"payload":"{\"password\":\"****\",\"n\":1,\"pin\":\"****\"}"}"#,
            ),
            ("user=an&password=ab c,d'e\n", "user=an&password=****\n"),
            (
                "<a><o:Password Type=\"x\">pw</o:Password><user>an</user></a>",
                "<a><o:Password Type=\"x\">****</o:Password><user>an</user></a>",
            ),
            (
                "<token><![CDATA[a<b]]></token><token/>",
                "<token><![CDATA[****]]></token><token/>",
            ),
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
            r#"{"password": "", "token": null, "secret": {"a": 1}, "pin": true}"#,
            r#"{"password": "{{pw}}", "token_type": "bearer"}"#,
            r#"["password", "token"]"#,
            r#"{"a": "password", "b": "x"}"#,
            "mật khẩu: không đúng, token hết hạn",
            "password == null, a <= b, token != x",
            "Set lại token: xong",
            "12:30:05 session:",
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
    fn free_text_hides_values_by_name() {
        let redactor = Redactor::new();
        for (text, shown) in [
            (
                "GET http://h/a?api_key=abc&q=1 lỗi",
                "GET http://h/a?api_key=****&q=1 lỗi",
            ),
            (
                r#"[{"key":"Authorization","value":"Bearer abc"},{"key":"A","value":"b"}]"#,
                r#"[{"key":"Authorization","value":"Bearer ****"},{"key":"A","value":"b"}]"#,
            ),
            (
                r#"[{"value":"abc","key":"X-Api-Key"},{"value":"b","key":"A"}]"#,
                r#"[{"value":"****","key":"X-Api-Key"},{"value":"b","key":"A"}]"#,
            ),
            (
                "expected { access_token: 'abc', user: 'an' } to not have it",
                "expected { access_token: '****', user: 'an' } to not have it",
            ),
            (
                "Authorization: Bearer a b\nCookie: a=1; b=2\nHost: h",
                "Authorization: Bearer ****\nCookie: ****\nHost: h",
            ),
            (
                "đăng nhập password=abc, sai",
                "đăng nhập password=****, sai",
            ),
            ("api_key: abc123 sai", "api_key: **** sai"),
            ("gửi Bearer abc12345, xong", "gửi Bearer ****, xong"),
            (
                "có eyJhbGciOiJIUzI1.eyJzdWIiOiJhbiJ9.c2ln. Hết",
                "có ****. Hết",
            ),
            ("nối postgres://u:pw@h/db", "nối postgres://u:****@h/db"),
        ] {
            assert_eq!(redactor.text(text), shown);
        }
    }

    #[test]
    fn a_long_text_is_read_only_once() {
        let redactor = knowing(&["s3cr3t"]);
        let one = r#"{"token":"v","n":["<",'\\', s3cr3t]},"#;
        let started = std::time::Instant::now();
        let shown = redactor.body(&one.repeat(50_000));
        assert_eq!(shown.matches(MASK).count(), 100_000);
        for piece in [
            "\"",
            "\\",
            "<",
            "password=",
            "a:",
            "://",
            "[",
            "eyJ",
            "%25",
            "&amp;",
            " ",
        ] {
            let text = piece.repeat(200_000);
            redactor.body(&text);
        }
        // Đọc lại từ đầu ở mỗi chỗ tìm thấy thì mất nhiều phút.
        assert!(started.elapsed().as_secs() < 30);
    }

    #[test]
    fn what_was_sent_and_received_is_remembered() {
        let mut redactor = Redactor::new();
        redactor.learn_auth(
            &Auth::new("basic")
                .with("username", "an")
                .with("password", "mật-khẩu-1"),
        );
        redactor.learn_auth(
            &Auth::new("apikey")
                .with("key", "X-Sub")
                .with("value", "kqxYzAbCdEfGh"),
        );
        assert_eq!(redactor.text("mật-khẩu-1 kqxYzAbCdEfGh"), "**** ****");
        assert_eq!(redactor.text("YW46beG6rXQta2jhuql1LTE="), MASK);
        assert_eq!(redactor.field("x-sub", "khác"), MASK);
    }

    #[test]
    fn short_secrets_are_named() {
        let mut short = Variable::new("pin", 123);
        short.kind = Some("secret".to_owned());
        let mut empty = Variable::new("chưa điền", "");
        empty.kind = Some("secret".to_owned());
        let mut scopes = Scopes::default();
        scopes.environment.values = vec![short, empty, Variable::new("a", "b")];
        assert_eq!(Redactor::too_short(&scopes), ["pin"]);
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
            ]}, "header": [{"key": "X-Auth-Token", "value": "{{phiên}}"}, {"key": "X-Token", "value": "ghi-thẳng-2"}],
                "body": {"mode": "raw", "raw": "{\"secret\": \"trong-body-3\"}"}}}]}]
        }))
        .unwrap();
        let mut redactor = Redactor::new();
        redactor.learn_collection(&collection);
        let mut scopes = Scopes::default();
        scopes.environment.values = vec![
            Variable::new("mã khách", "khách-hàng-1"),
            Variable::new("accessToken", "ey.abc.123"),
            Variable::new("phiên", "a1b2"),
            Variable::new("password", "password"),
            Variable::new("tên", "nguyễn-văn-1"),
        ];
        redactor.learn(&scopes);
        assert_eq!(
            redactor.text("khách-hàng-1 ey.abc.123 viết-thẳng-1 a1b2 ghi-thẳng-2 trong-body-3"),
            "**** **** **** **** **** ****"
        );
        // Mật khẩu là một từ thông thường mà che khắp nơi thì không đọc được báo cáo nữa.
        let same = "admin password nguyễn-văn-1 quản-trị-1 X-Mã";
        assert_eq!(redactor.text(same), same);
    }
}

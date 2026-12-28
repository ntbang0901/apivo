mod fields;
mod fragments;
mod known;
mod learn;
mod names;

use std::{borrow::Cow, collections::HashSet};

use serde_json::{Map, Value};

use fields::{scheme_length, worth_hiding};
use known::{Known, Trust};
use learn::container;

pub const MASK: &str = fields::MASKED;

/// Shorter values match too much ordinary text; masking them would make reports unreadable.
const SHORTEST: usize = 4;

/// Whether a name sounds like a secret's: `userName` does not, `password` and `x-api-key` do.
pub(crate) fn is_secret_name(name: &str) -> bool {
    names::is_key(name)
}

/// Masks secret values before they are printed or written to a report.
///
/// Secrets are recognised two ways: a known value is masked everywhere, and a field named like
/// `password` is masked even when its value is unknown. Over-masking beats leaking.
#[derive(Clone, Debug, Default)]
pub struct Redactor {
    known: Known,
    /// Variables the collection uses to sign in.
    logins: HashSet<String>,
    /// Lowercased field names the collection uses to send credentials.
    names: HashSet<String>,
    /// JSON variables already read, so they are not read again after every script.
    read: HashSet<u64>,
    off: bool,
}

impl Redactor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Masks nothing, not even auth headers.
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
        // Masking "true" or "null" would break all JSON in the report.
        if self.known.is(secret) || !worth_hiding(secret) {
            return;
        }
        match container(secret) {
            Some(parts) => {
                self.known.add(secret, Trust::WholeOnly);
                self.learn_parts(&parts, true, false);
            }
            None => self.known.add(secret, Trust::Sure),
        }
    }

    /// Like [`Redactor::hide`], and also finds the value inside base64 text.
    pub fn hide_encoded(&mut self, secret: &str) {
        self.hide(secret);
        if worth_hiding(secret) {
            self.known.add_base64(secret);
        }
    }

    /// Remembers the value if its name shows it is secret, for `.env` variables.
    pub fn hide_named(&mut self, name: &str, value: &str) {
        if names::is_key(name) || fields::has_key_prefix(value) {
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

    /// An auth parameter's value for printing, masked when its name shows it is secret.
    pub fn named(&self, name: &str, value: &str) -> String {
        if !self.off && names::is_key(name) && worth_hiding(value) {
            MASK.to_owned()
        } else {
            self.text(value).into_owned()
        }
    }

    /// Whether text the user typed in the wrong place is a key.
    pub fn looks_like_key(text: &str) -> bool {
        fields::looks_like_key(text)
    }

    /// Any text to print: names, errors, console lines, URLs.
    pub fn text<'a>(&self, text: &'a str) -> Cow<'a, str> {
        self.read(text, |_| vec![])
    }

    /// Masks known values only, without guessing from names. For source code, where
    /// `token = getToken()` is not a secret.
    pub fn known<'a>(&self, text: &'a str) -> Cow<'a, str> {
        if self.off {
            return Cow::Borrowed(text);
        }
        fields::replace(text, self.known.spots(text))
    }

    /// Like [`Redactor::known`], in every string, number and field name of a JSON value.
    pub fn known_value(&self, value: Value) -> Value {
        match value {
            Value::String(text) => match self.known(&text) {
                Cow::Borrowed(_) => Value::String(text),
                Cow::Owned(shown) => Value::String(shown),
            },
            Value::Array(items) => items
                .into_iter()
                .map(|item| self.known_value(item))
                .collect(),
            Value::Object(fields) => {
                let shown = fields
                    .into_iter()
                    .map(|(key, value)| (self.known(&key).into_owned(), self.known_value(value)));
                Value::Object(shown.collect())
            }
            Value::Number(number) if !self.off && self.known.is(&number.to_string()) => MASK.into(),
            other => other,
        }
    }

    /// `more` is the reading specific to this kind of text.
    fn read<'a>(&self, text: &'a str, more: impl FnOnce(&'a str) -> fields::Spots) -> Cow<'a, str> {
        if self.off {
            return Cow::Borrowed(text);
        }
        let mut spots = self.known.spots(text);
        spots.extend(fields::in_text(text, &|name| self.is_secret(name)));
        spots.extend(more(text));
        fields::replace(text, spots)
    }

    /// The value of a named field: header, URL parameter, form field, variable.
    pub fn field(&self, name: &str, value: &str) -> String {
        if self.off || !self.is_secret(name) {
            self.text(value).into_owned()
        } else {
            self.secret_field(value)
        }
    }

    fn secret_field(&self, value: &str) -> String {
        let (scheme, secret) = value.split_at(scheme_length(value));
        if worth_hiding(secret) {
            format!("{scheme}{MASK}")
        } else {
            self.text(value).into_owned()
        }
    }

    /// Text known to be a URL.
    pub fn url(&self, url: &str) -> String {
        self.read(url, |url| fields::in_url(url, &|name| self.is_secret(name)))
            .into_owned()
    }

    /// A body or free text to print. Also understands forms and multipart.
    pub fn body(&self, text: &str) -> String {
        self.read(text, |text| {
            let is_secret = |name: &str| self.is_secret(name);
            let mut spots = fields::in_form(text, &is_secret);
            spots.extend(fields::in_multipart(text, &is_secret));
            spots
        })
        .into_owned()
    }

    /// Masks in every string. Keys stay, because other programs look them up.
    pub fn value(&self, value: Value) -> Value {
        self.walk(value, None)
    }

    /// The user's data held in a field called `name`. Unlike [`Redactor::value`], every sensitively named
    /// field inside is masked, however deep.
    pub fn part(&self, name: &str, value: Value) -> Value {
        self.walk(value, Some(self.is_secret(name)))
    }

    /// `is_named`: the value sits in a sensitively named field; `None` ignores names.
    fn walk(&self, value: Value, is_named: Option<bool>) -> Value {
        match value {
            _ if self.off => value,
            Value::String(text) if is_named == Some(true) => self.secret_field(&text).into(),
            Value::String(text) => match self.text(&text) {
                Cow::Borrowed(_) => Value::String(text),
                Cow::Owned(shown) => Value::String(shown),
            },
            Value::Array(items) => {
                let shown = items.into_iter().map(|item| self.walk(item, is_named));
                shown.collect()
            }
            Value::Object(fields) => {
                let named = is_named.map(|is_named| self.named_parts(&fields, is_named));
                let shown = fields.into_iter().enumerate().map(|(index, (key, value))| {
                    let is_named = named.as_ref().map(|named| named[index]);
                    (key, self.walk(value, is_named))
                });
                Value::Object(shown.collect::<Map<_, _>>())
            }
            Value::Number(number)
                if is_named == Some(true) || self.known.is(&number.to_string()) =>
            {
                MASK.into()
            }
            other => other,
        }
    }

    /// Which fields of an object are secret, in field order. In `{"key": name, "value": …}` objects the
    /// name is in the first and only `value` is masked.
    fn named_parts(&self, fields: &Map<String, Value>, is_named: bool) -> Vec<bool> {
        let name = ["key", "name"]
            .iter()
            .find_map(|key| fields.get(*key)?.as_str());
        let pair = name.filter(|_| fields.contains_key("value")).map(|name| {
            // The user said it is secret, so mask it whatever its name.
            self.is_secret(name) || fields.get("type").is_some_and(|kind| kind == "secret")
        });
        let judge = |key: &String| match pair {
            Some(is_secret) => is_secret && key == "value",
            None => is_named || self.is_secret(key),
        };
        fields.keys().map(judge).collect()
    }

    /// Whether data that cannot be read as text contains a known secret.
    pub fn is_in(&self, bytes: &[u8]) -> bool {
        !self.off && self.known.is_in(bytes)
    }

    /// Trailing bytes of `text` that may start a known value. Whoever masks streaming text holds that
    /// many back until the next piece decides.
    pub fn unfinished(&self, text: &str) -> usize {
        match self.off {
            true => 0,
            false => self.known.unfinished(text),
        }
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
    fn source_code_only_loses_known_values() {
        let redactor = knowing(&["s3cr3t"]);
        assert_eq!(
            redactor.known("const token = layToken('s3cr3t');"),
            "const token = layToken('****');"
        );
        assert_eq!(Redactor::off().known("s3cr3t"), "s3cr3t");
        let value = serde_json::json!({ "xem s3cr3t": ["s3cr3t", 1, null] });
        assert_eq!(
            redactor.known_value(value),
            serde_json::json!({ "xem ****": ["****", 1, null] })
        );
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
            // An unknown first word may be the key itself.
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
        // Keys stay: report readers look them up by name.
        assert_eq!(
            redactor.value(json!({"a": ["x s3cr3t", 1, 48213377], "s3cr3t": null})),
            json!({"a": ["x ****", 1, "****"], "s3cr3t": null})
        );
    }

    #[test]
    fn a_part_is_judged_by_the_names_inside() {
        let mut redactor = knowing(&["s3cr3t"]);
        let value = json!({
            "user": "an s3cr3t", "password": "x", "more": [{"key": "Token", "value": 7}, {"pin": "{{pin}}"}]
        });
        let shown = json!({
            "user": "an ****", "password": "****", "more": [{"key": "Token", "value": "****"}, {"pin": "{{pin}}"}]
        });
        assert_eq!(redactor.part("account", value.clone()), shown);
        assert_eq!(
            redactor.part("tokens", json!({"a": ["x"]})),
            json!({"a": ["****"]})
        );
        redactor.off = true;
        assert_eq!(redactor.part("account", value.clone()), value);
    }

    #[test]
    fn secrets_inside_a_variable_are_learned() {
        let object = json!({"user": "nguyễn-an-1", "pin": "Trong-object-1", "ttl": 3600,
            "more": [{"key": "api_key", "value": "Trong-cặp-1"}]});
        let secret = |value: Value| Variable {
            kind: Some("secret".into()),
            ..Variable::new("x", value)
        };
        for (variable, shown) in [
            (
                Variable::new("tài khoản", object.clone()),
                "nguyễn-an-1 **** **** 3600",
            ),
            (
                Variable::new("tài khoản", object.to_string()),
                "nguyễn-an-1 **** **** 3600",
            ),
            (secret(object.clone()), "**** **** **** 3600"),
            (secret(object.to_string().into()), "**** **** **** 3600"),
            (
                secret(json!(["nguyễn-an-1", "Trong-object-1", ["Trong-cặp-1"]])),
                "**** **** **** 3600",
            ),
        ] {
            let mut redactor = Redactor::new();
            redactor.learn_variable(&variable);
            assert_eq!(
                redactor.text("nguyễn-an-1 Trong-object-1 Trong-cặp-1 3600"),
                shown
            );
            // Field names inside a secret object are not secret.
            assert_eq!(
                redactor.text(r#""pin":null, "more":["#),
                r#""pin":null, "more":["#
            );
        }
    }

    #[test]
    fn a_secret_is_known_without_the_spaces_around_it() {
        let redactor = knowing(&["  dán thừa \n"]);
        assert_eq!(redactor.text("[dán thừa] [  dán thừa \n]"), "[****] [****]");
    }

    #[test]
    fn keys_of_well_known_services_are_recognised() {
        let mut redactor = Redactor::new();
        let known = "whsec_dữ-liệu-thử";
        redactor.hide_named("lạ", known);
        redactor.hide_named("cũng lạ", "sk_live_là gì");
        assert_eq!(redactor.text(known), MASK);
        assert_eq!(redactor.text("sk_live_là gì"), "sk_live_là gì");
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
            ("/maps?key=q7Rm2Kx9Tb4Wn8Lp3Vd6", "/maps?key=****"),
            ("/cb?code=4%2F0AX4XfWhLp9q&state=1", "/cb?code=****&state=1"),
            ("/x?KEY=f47ac10b-58cc-4372-a567-0e02b2c3d479", "/x?KEY=****"),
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
            "/x?code=404&key=ten-san-pham",
            "/x?key={{khoa}}&code=SKU2024",
            "/x?sort_key=ngay2024tao",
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
        let long: String = (0..50_000).map(|n| n.to_string()).collect();
        let long = format!("eyJhbGci{long}");
        let redactor = knowing(&["s3cr3t", "sk-Zx1Cv2Bn3Mq4", &long]);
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
            "eyJhbGci",
            "sk-Zx1",
            "sk-Zx1Cv2 ",
        ] {
            let text = piece.repeat(200_000);
            redactor.body(&text);
        }
        // Another value matching the secret for its first eight thousand characters.
        redactor.body(&format!("{}x", &long[..8000]).repeat(200));
        // Rereading from the start at each hit would take minutes.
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
        // Masking a common-word password everywhere would make reports unreadable.
        let same = "admin password nguyễn-văn-1 quản-trị-1 X-Mã";
        assert_eq!(redactor.text(same), same);
    }
}

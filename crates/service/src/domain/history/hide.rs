//! Lịch sử nằm lâu trên đĩa nên không giữ token và mật khẩu ở dạng đọc được.

mod auth;
mod typed;

use s1post_core::Auth;
use s1post_model::Collection;
use s1post_runner::{MASK, Redactor};
use s1post_store::{CheckDoc, Field, RequestDoc, Scripts};
use serde_json::Value;

use crate::{
    ApiError,
    domain::request::{
        plan::Plan,
        report::{HopView, Pair, SendReport, VisualizerView},
    },
};
pub(crate) use auth::each_secret;
use auth::{auths, every_auth, hide_param};
use typed::{Writing, hide_typed, typed_secrets};

#[derive(Clone)]
pub(crate) struct Hider {
    known: Redactor,
    /// Biết thêm cả mật khẩu gõ thẳng mà ngắn hay là một từ thông thường. Không dùng cho tên và
    /// tên miền, vì che nhầm ở đó thì không nhận ra lần gửi nào nữa.
    strict: Redactor,
}

impl Hider {
    pub fn new(plan: &Plan, doc: &RequestDoc, known: Redactor) -> Self {
        Self::build(auths(plan), [doc], known)
    }

    /// Cho cả một collection, khi không biết trước request nào sẽ chạy.
    pub fn whole<'a>(
        collection: &Collection,
        docs: impl IntoIterator<Item = &'a RequestDoc>,
        known: Redactor,
    ) -> Self {
        Self::build(every_auth(collection), docs, known)
    }

    fn build<'a>(
        auths: Vec<&Auth>,
        docs: impl IntoIterator<Item = &'a RequestDoc>,
        known: Redactor,
    ) -> Self {
        let mut strict = known.clone();
        for auth in auths {
            for (name, value) in &auth.params {
                each_secret(&auth.kind, name, value, &mut |secret| strict.hide(secret));
            }
        }
        for doc in docs {
            learn_typed(doc, &mut strict);
        }
        Self { known, strict }
    }

    /// Biết thêm bí mật trong lúc chạy, ví dụ token vừa đăng nhập được.
    pub fn learn(&mut self, learn: impl Fn(&mut Redactor)) {
        learn(&mut self.known);
        learn(&mut self.strict);
    }

    pub fn redactor(&self) -> &Redactor {
        &self.known
    }

    /// Body của response, trước khi ghi xuống đĩa. Không phải chữ mà có bí mật bên trong thì bỏ hẳn.
    pub fn response_body(&self, body: &[u8]) -> Option<Vec<u8>> {
        match std::str::from_utf8(body) {
            Ok(text) => Some(self.strict.body(text).into_bytes()),
            Err(_) => (!self.strict.is_in(body)).then(|| body.to_vec()),
        }
    }

    pub fn values(&self, values: &[Value]) -> Vec<Value> {
        let hide = |value: &Value| self.strict.value(value.clone());
        values.iter().map(hide).collect()
    }

    /// Một ô tên `name`: tên như `password` thì che cả giá trị.
    pub fn field(&self, name: &str, value: &str) -> String {
        self.strict.field(name, value)
    }

    pub fn name(&self, name: &str) -> String {
        self.known.known(name).into_owned()
    }

    pub fn text(&self, text: &str) -> String {
        self.strict.text(text).into_owned()
    }

    /// Body của một response.
    pub fn body(&self, text: &str) -> String {
        self.typed(text)
    }

    pub fn is_in(&self, bytes: &[u8]) -> bool {
        self.strict.is_in(bytes)
    }

    fn typed(&self, text: &str) -> String {
        hide_typed(&self.strict.body(text), Writing::Body)
    }

    pub fn url(&self, url: &str) -> String {
        let (address, query) = url.split_at(url.find(['?', '#']).unwrap_or(url.len()));
        let address = self.known.url(address);
        let query = self.strict.url(query);
        let password = address.find("://").and_then(|at| {
            let start = at + 3;
            let host = &address[start..];
            let login = &host[..host.find('/').unwrap_or(host.len())];
            let login = &login[..login.rfind('@')?];
            Some(start + login.find(':')? + 1..start + login.len())
        });
        match password {
            Some(range) if !is_template(&address[range.clone()]) => {
                format!(
                    "{}{MASK}{}{query}",
                    &address[..range.start],
                    &address[range.end..]
                )
            }
            _ => address + &query,
        }
    }

    pub fn header(&self, name: &str, value: &str) -> String {
        if name.eq_ignore_ascii_case("set-cookie") {
            // Tên và thuộc tính của cookie giúp hiểu server đã làm gì, chỉ giá trị mới là bí mật.
            let (pair, rest) = value.split_at(value.find(';').unwrap_or(value.len()));
            let name = pair.split_once('=').map_or("", |(name, _)| name);
            // Che riêng từng phần: tên như `session` làm cả `****;` bị coi là giá trị, mất dấu `;`.
            return format!("{}={MASK}{}", self.text(name), self.text(rest));
        }
        let credentials = value.split_once(' ').map_or(value, |(_, rest)| rest);
        if is_template(value) || is_template(credentials) {
            return self.text(value);
        }
        self.strict.field(name, value)
    }

    fn pairs(&self, pairs: &[Pair]) -> Vec<Pair> {
        let hide = |pair: &Pair| Pair {
            name: pair.name.clone(),
            value: self.header(&pair.name, &pair.value),
            secret: false,
        };
        pairs.iter().map(hide).collect()
    }

    pub fn report(&self, report: &SendReport) -> SendReport {
        let mut report = report.clone();
        report.hops = report.hops.iter().map(|hop| self.hop(hop)).collect();
        if let Some(response) = &mut report.response {
            response.headers = self.pairs(&response.headers);
            response.trailers = self.pairs(&response.trailers);
        }
        if let Some(error) = &mut report.error {
            error.message = self.text(&error.message);
            error.hint = error.hint.as_deref().map(|hint| self.text(hint));
        }
        for test in &mut report.tests {
            test.name = self.text(&test.name);
            test.message = test.message.as_deref().map(|message| self.text(message));
        }
        for problem in &mut report.script_errors {
            problem.message = self.text(&problem.message);
            problem.stack = problem.stack.as_deref().map(|stack| self.text(stack));
        }
        for warning in &mut report.warnings {
            *warning = self.text(warning);
        }
        if let Some(VisualizerView {
            template,
            data,
            options,
        }) = &mut report.visualizer
        {
            *template = self.text(template);
            *data = self.strict.value(data.take());
            *options = self.strict.value(options.take());
        }
        report
    }

    fn hop(&self, hop: &HopView) -> HopView {
        let mut hop = hop.clone();
        hop.url = self.url(&hop.url);
        hop.masked_url = None;
        hop.headers = self.pairs(&hop.headers);
        hop.body.text = hop.body.text.map(|text| self.typed(&text));
        hop.body.masked = None;
        if let Some(response) = &mut hop.response {
            response.headers = self.pairs(&response.headers);
            // Body của response đã được lưu riêng.
            response.body.text = None;
            response.body.masked = None;
        }
        hop
    }

    /// Request ở dạng JSON, chỉ còn những chữ đọc được mà không lộ gì.
    pub fn request(&self, doc: &RequestDoc) -> Result<Value, ApiError> {
        let mut doc = doc.clone();
        doc.url = self.url(&doc.url);
        self.fields(&mut doc.params);
        self.fields(&mut doc.path_params);
        for header in &mut doc.headers {
            header.value = header
                .value
                .as_deref()
                .map(|value| self.header(&header.name, value));
        }
        if let Some(auth) = &mut doc.auth {
            for (name, value) in &mut auth.params {
                hide_param(&auth.kind, name, value);
            }
        }
        let saved = doc.saved_bodies.iter_mut().map(|saved| &mut saved.body);
        for body in saved.chain([&mut doc.body]) {
            body.text = self.typed(&body.text);
            body.query = self.typed(&body.query);
            body.variables = self.typed(&body.variables);
            self.fields(&mut body.form);
            for part in &mut body.parts {
                part.value = self.strict.field(&part.name, &part.value);
            }
        }
        for check in &mut doc.checks {
            if let Some(shown) = hidden_expectation(check, &self.strict) {
                check.value = Some(shown.into());
            }
        }
        let Scripts {
            before_request,
            after_response,
        } = &mut doc.scripts;
        for script in [before_request, after_response] {
            *script = hide_typed(&self.strict.known(script), Writing::Script);
        }
        let mut shown = serde_json::to_value(doc)?;
        self.strings(&mut shown);
        Ok(shown)
    }

    fn fields(&self, fields: &mut [Field]) {
        for field in fields {
            field.value = field
                .value
                .as_deref()
                .map(|value| self.strict.field(&field.name, value));
        }
    }

    /// Che ở mọi chỗ còn lại: mô tả, khóa lạ. Không đụng tới tên khóa và kiểu, để còn đọc lại được.
    /// Script đã che riêng, vì che theo tên thì hỏng cả câu lệnh.
    fn strings(&self, value: &mut Value) {
        match value {
            Value::String(text) => *text = self.text(text),
            Value::Array(items) => items.iter_mut().for_each(|item| self.strings(item)),
            Value::Object(fields) => {
                let named = fields
                    .iter_mut()
                    .filter(|(key, _)| !["type", "method", "scripts"].contains(&key.as_str()));
                named.for_each(|(_, value)| self.strings(value));
            }
            _ => {}
        }
    }
}

/// Giá trị mong đợi sau khi che, khi tên nào đó trên đường dẫn nghe như của một bí mật.
pub(crate) fn hidden_expectation(check: &CheckDoc, strict: &Redactor) -> Option<String> {
    // Kiểu và độ dài không nói ra giá trị.
    if matches!(check.op.as_str(), "type" | "length") {
        return None;
    }
    let value = check.expected();
    let names = check.path.split(|c: char| "$.[]'\"/@()=, ".contains(c));
    let mut shown = names.map(|name| strict.field(name, &value));
    shown.find(|shown| *shown != value)
}

/// Mật khẩu gõ thẳng trong body hay script còn hiện lại trong lỗi và kết quả kiểm tra. Từ thông
/// thường thì chỉ che tại chỗ, để những câu đó còn đọc được.
fn learn_typed(doc: &RequestDoc, strict: &mut Redactor) {
    let Scripts {
        before_request,
        after_response,
    } = &doc.scripts;
    let bodies = doc.saved_bodies.iter().map(|saved| &saved.body);
    let bodies = bodies.chain([&doc.body]);
    let texts = bodies
        .flat_map(|body| [&body.text, &body.query, &body.variables])
        .map(|text| (text, Writing::Body));
    let scripts = [before_request, after_response].map(|text| (text, Writing::Script));
    for (text, writing) in texts.chain(scripts) {
        for spot in typed_secrets(text, writing) {
            let value = &text[spot];
            if value.chars().count() >= 8 && value.contains(|c: char| c.is_ascii_digit()) {
                strict.hide(value);
            }
        }
    }
    for check in &doc.checks {
        let value = check.expected();
        // Giá trị này nằm trong tên test, và trong câu báo hỏng.
        if hidden_expectation(check, strict).is_some()
            && value.chars().count() >= 8
            && value.contains(|c: char| c.is_ascii_digit())
        {
            strict.hide(&value);
        }
    }
}

/// Còn nguyên `{{biến}}` thì chưa có gì để lộ, và người dùng cần thấy nó.
pub(crate) fn is_template(value: &str) -> bool {
    let value = value.trim();
    value.starts_with("{{") && value.ends_with("}}") && !value[2..].contains("{{")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn hider(secrets: &[&str]) -> Hider {
        let mut strict = Redactor::new();
        secrets.iter().for_each(|secret| strict.hide(secret));
        Hider {
            known: Redactor::new(),
            strict,
        }
    }

    #[test]
    fn addresses_stay_recognizable() {
        let hider = hider(&["test"]);
        for (url, shown) in [
            ("https://test.vn/test?a=test", "https://test.vn/test?a=****"),
            ("https://an:mk@a.vn/x@y", "https://an:****@a.vn/x@y"),
            ("https://an@a.vn", "https://an@a.vn"),
            ("https://{{u}}:{{p}}@a.vn", "https://{{u}}:{{p}}@a.vn"),
            ("{{goc}}/đơn", "{{goc}}/đơn"),
            ("", ""),
        ] {
            assert_eq!(hider.url(url), shown);
        }
    }

    #[test]
    fn a_request_keeps_its_variables_and_loses_what_was_typed() {
        let doc: RequestDoc = serde_json::from_value(json!({
            "name": "Đăng nhập", "url": "{{goc}}/vao",
            "params": [{ "name": "api_key", "value": "abc" }, { "name": "q", "value": "xin chào" }],
            "headers": [
                { "name": "Authorization", "value": "Bearer {{token}}" },
                { "name": "X-Api-Key", "value": "k1" },
                { "name": "Accept" },
            ],
            "auth": { "type": "oauth2", "clientSecret": "s1", "scope": "đọc",
                "password": "{{pw}}", "tokenParams": [{ "name": "client_secret", "value": "s2" }] },
            "body": { "type": "json", "text": "{\"password\": \"mk\", \"user\": \"an\"}" },
        }))
        .unwrap();
        let shown = hider(&[]).request(&doc).unwrap();
        assert_eq!(shown["params"][0]["value"], MASK);
        assert_eq!(shown["params"][1]["value"], "xin chào");
        assert_eq!(shown["headers"][0]["value"], "Bearer {{token}}");
        assert_eq!(shown["headers"][1]["value"], MASK);
        assert_eq!(
            shown["auth"],
            json!({ "type": "oauth2", "clientSecret": MASK, "scope": "đọc",
                "password": "{{pw}}", "tokenParams": [{ "name": "client_secret", "value": MASK }] })
        );
        assert_eq!(
            shown["body"]["text"],
            "{\"password\": \"****\", \"user\": \"an\"}"
        );
    }

    #[test]
    fn cookies_keep_their_name_and_rules() {
        assert_eq!(
            hider(&[]).header("Set-Cookie", "phien=abc; Path=/; HttpOnly"),
            "phien=****; Path=/; HttpOnly"
        );
        assert_eq!(
            hider(&[]).header("Set-Cookie", "session=s-1; Path=/; HttpOnly"),
            "session=****; Path=/; HttpOnly"
        );
    }
}

//! Lịch sử nằm lâu trên đĩa nên không giữ token và mật khẩu ở dạng đọc được.

mod typed;

use s1post_core::{Auth, Scopes};
use s1post_model::Node;
use s1post_runner::{MASK, Redactor};
use s1post_store::{Field, RequestDoc, Scripts};
use serde_json::{Map, Value};

use crate::{
    ApiError,
    domain::request::{
        plan::Plan,
        report::{HopView, Pair, SendReport, VisualizerView},
    },
};
use typed::{hide_typed, typed_secrets};

pub(super) struct Hider {
    known: Redactor,
    /// Biết thêm cả mật khẩu gõ thẳng mà ngắn hay là một từ thông thường. Không dùng cho tên và
    /// tên miền, vì che nhầm ở đó thì không nhận ra lần gửi nào nữa.
    strict: Redactor,
}

impl Hider {
    /// `after` là các biến sau khi chạy script: script có thể vừa nhận thêm bí mật, ví dụ token
    /// đăng nhập.
    pub fn new(plan: &Plan, doc: &RequestDoc, after: Option<&Scopes>) -> Self {
        let mut known = Redactor::new();
        known.learn_logins(&plan.collection);
        known.learn(&Scopes {
            environment: plan.environment.clone(),
            globals: plan.globals.clone(),
            collection: plan.variables.clone(),
            ..Scopes::default()
        });
        if let Some(scopes) = after {
            known.learn(scopes);
        }
        let mut strict = known.clone();
        for auth in auths(plan) {
            for (name, value) in &auth.params {
                each_secret(&auth.kind, name, value, &mut |secret| strict.hide(secret));
            }
        }
        // Mật khẩu gõ thẳng trong body hay script còn hiện lại trong lỗi và kết quả kiểm tra. Từ thông
        // thường thì chỉ che tại chỗ, để những câu đó còn đọc được.
        let Scripts {
            before_request,
            after_response,
        } = &doc.scripts;
        let bodies = doc.saved_bodies.iter().map(|saved| &saved.body);
        let bodies = bodies.chain([&doc.body]);
        let texts = bodies.flat_map(|body| [&body.text, &body.query, &body.variables]);
        for text in texts.chain([before_request, after_response]) {
            for value in typed_secrets(text).into_iter().map(|spot| &text[spot]) {
                if value.chars().count() >= 8 && value.contains(|c: char| c.is_ascii_digit()) {
                    strict.hide(value);
                }
            }
        }
        Self { known, strict }
    }

    pub fn name(&self, name: &str) -> String {
        self.known.text(name).into_owned()
    }

    pub fn text(&self, text: &str) -> String {
        self.strict.text(text).into_owned()
    }

    fn typed(&self, text: &str) -> String {
        hide_typed(&self.strict.body(text))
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

    fn header(&self, name: &str, value: &str) -> String {
        if name.eq_ignore_ascii_case("set-cookie") {
            // Tên và thuộc tính của cookie giúp hiểu server đã làm gì, chỉ giá trị mới là bí mật.
            let (pair, rest) = value.split_at(value.find(';').unwrap_or(value.len()));
            let name = pair.split_once('=').map_or("", |(name, _)| name);
            return self.text(&format!("{name}={MASK}{rest}"));
        }
        let credentials = value.split_once(' ').map_or(value, |(_, rest)| rest);
        if is_template(value) || is_template(credentials) {
            return self.text(value);
        }
        self.strict.header(name, value)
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
            *data = self.strict.value(data);
            *options = self.strict.value(options);
        }
        report
    }

    fn hop(&self, hop: &HopView) -> HopView {
        let mut hop = hop.clone();
        hop.url = self.url(&hop.url);
        hop.headers = self.pairs(&hop.headers);
        hop.body.text = hop.body.text.map(|text| self.typed(&text));
        if let Some(response) = &mut hop.response {
            response.headers = self.pairs(&response.headers);
            // Body của response đã được lưu riêng.
            response.body.text = None;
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
        let Scripts {
            before_request,
            after_response,
        } = &mut doc.scripts;
        for script in [before_request, after_response] {
            *script = hide_typed(script);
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

    /// Che những bí mật đã biết ở mọi chỗ còn lại: script, mô tả, khóa lạ. Không đụng tới tên khóa
    /// và kiểu, để còn đọc lại được.
    fn strings(&self, value: &mut Value) {
        match value {
            Value::String(text) => *text = self.text(text),
            Value::Array(items) => items.iter_mut().for_each(|item| self.strings(item)),
            Value::Object(fields) => {
                let named = fields
                    .iter_mut()
                    .filter(|(key, _)| !["type", "method"].contains(&key.as_str()));
                named.for_each(|(_, value)| self.strings(value));
            }
            _ => {}
        }
    }
}

/// Còn nguyên `{{biến}}` thì chưa có gì để lộ, và người dùng cần thấy nó.
fn is_template(value: &str) -> bool {
    let value = value.trim();
    value.starts_with("{{") && value.ends_with("}}") && !value[2..].contains("{{")
}

/// Xác thực của request và của mọi cấp chứa nó.
fn auths(plan: &Plan) -> Vec<&Auth> {
    fn find<'a>(nodes: &'a [Node], target: &str) -> Option<Vec<&'a Auth>> {
        nodes.iter().find_map(|node| match node {
            Node::Item(item) if item.id.as_deref() == Some(target) => {
                Some(item.request.auth.iter().collect())
            }
            Node::Item(_) => None,
            Node::Folder(folder) => {
                let mut found = find(&folder.nodes, target)?;
                found.extend(&folder.auth);
                Some(found)
            }
        })
    }
    let mut found = find(&plan.collection.nodes, &plan.target).unwrap_or_default();
    found.extend(&plan.collection.auth);
    found
}

fn is_secret_param(kind: &str, name: &str) -> bool {
    kind == "apikey" && name == "value" || Redactor::new().named(name, "") == MASK
}

/// Tên của ô trong bảng `[{ name, value }]`, ví dụ tham số gửi kèm khi xin token OAuth.
fn row_name(row: &Map<String, Value>) -> Option<&str> {
    row.get("value")?;
    row.get("name").or_else(|| row.get("key"))?.as_str()
}

fn each_secret(kind: &str, name: &str, value: &Value, tell: &mut impl FnMut(&str)) {
    match value {
        Value::String(text) if is_secret_param(kind, name) && !is_template(text) => tell(text),
        Value::Array(rows) => rows
            .iter()
            .for_each(|row| each_secret(kind, name, row, tell)),
        Value::Object(row) => {
            let own = row_name(row);
            for (key, value) in row {
                let name = own.filter(|_| key == "value").unwrap_or(key);
                each_secret(kind, name, value, tell);
            }
        }
        _ => {}
    }
}

fn hide_param(kind: &str, name: &str, value: &mut Value) {
    match value {
        Value::String(text) => {
            if is_secret_param(kind, name) && !text.is_empty() && !is_template(text) {
                *text = MASK.to_owned();
            }
        }
        Value::Array(rows) => rows.iter_mut().for_each(|row| hide_param(kind, name, row)),
        Value::Object(row) => {
            let own = row_name(row).map(str::to_owned);
            for (key, value) in row {
                let name = own.as_deref().filter(|_| key == "value").unwrap_or(key);
                hide_param(kind, name, value);
            }
        }
        _ => {}
    }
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
    }
}

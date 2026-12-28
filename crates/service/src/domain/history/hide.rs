//! History stays on disk for long, so it keeps no readable tokens or passwords.

mod auth;
mod typed;

use s1post_core::Auth;
use s1post_model::Collection;
use s1post_runner::{MASK, Redactor};
use s1post_store::{Field, RequestDoc, Scripts};
use serde_json::Value;

use crate::{
    ApiError,
    domain::request::{
        plan::Plan,
        report::{HopView, Pair, SendReport, VisualizerView},
    },
};
use auth::{auths, every_auth, hide_param};
use s1post_shared::secrets::{each_secret, hidden_expectation, is_template};
use typed::{Writing, hide_typed, typed_secrets};

#[derive(Clone)]
pub(crate) struct Hider {
    known: Redactor,
    /// Also learns typed passwords that are short or ordinary words. Not used for names and hosts,
    /// where over-masking would make sends unrecognisable.
    strict: Redactor,
}

impl Hider {
    pub fn new(plan: &Plan, doc: &RequestDoc, known: Redactor) -> Self {
        Self::build(auths(plan), [doc], known)
    }

    /// For a whole collection, when the request to run is not known in advance.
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

    /// Learns secrets during the run, such as a token just obtained.
    pub fn learn(&mut self, learn: impl Fn(&mut Redactor)) {
        learn(&mut self.known);
        learn(&mut self.strict);
    }

    pub fn redactor(&self) -> &Redactor {
        &self.known
    }

    /// The response body before it goes to disk. Non-text containing a secret is dropped entirely.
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

    /// A field called `name`: a name like `password` masks the whole value.
    pub fn field(&self, name: &str, value: &str) -> String {
        self.strict.field(name, value)
    }

    pub fn name(&self, name: &str) -> String {
        self.known.known(name).into_owned()
    }

    pub fn text(&self, text: &str) -> String {
        self.strict.text(text).into_owned()
    }

    /// A response body.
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
            // Cookie names and attributes help understand what the server did; only the value is
            // secret.
            let (pair, rest) = value.split_at(value.find(';').unwrap_or(value.len()));
            let name = pair.split_once('=').map_or("", |(name, _)| name);
            // Mask each part separately: a name like `session` would make all of `****;` the value
            // and lose the `;`.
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
            // The response body is stored separately.
            response.body.text = None;
            response.body.masked = None;
        }
        hop
    }

    /// The request as JSON, keeping only text that leaks nothing.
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

    /// Mask everywhere else: descriptions, unknown keys. Key names and types stay so it can be read
    /// back. Scripts are masked separately, since masking by name would break statements.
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

/// A password typed in a body or script reappears in errors and test results. Ordinary words are
/// masked only in place, so those sentences stay readable.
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
        // This value appears in the test name and in the failure message.
        if hidden_expectation(check, strict).is_some()
            && value.chars().count() >= 8
            && value.contains(|c: char| c.is_ascii_digit())
        {
            strict.hide(&value);
        }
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
        assert_eq!(
            hider(&[]).header("Set-Cookie", "session=s-1; Path=/; HttpOnly"),
            "session=****; Path=/; HttpOnly"
        );
    }
}
